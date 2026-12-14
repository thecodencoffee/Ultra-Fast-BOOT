//! Page-aligned owned guest RAM with checked address translation.
use fastsys_types::{FastsysError, GuestAddress, GuestRange};
use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::collections::BTreeMap;
use std::mem::align_of;
use std::ptr::{self, NonNull};

/// One uniquely owned page-aligned guest RAM region.
pub struct AlignedRegion {
    range: GuestRange,
    page_size: usize,
    layout: Layout,
    ptr: NonNull<u8>,
}

impl AlignedRegion {
    /// Allocates zeroed backing for a non-empty page-aligned guest range.
    pub fn new(base: GuestAddress, length: usize, page_size: usize) -> Result<Self, FastsysError> {
        if length == 0 || length > isize::MAX as usize {
            return Err(FastsysError::InvalidArgument(
                "invalid guest RAM allocation length",
            ));
        }
        if !page_size.is_power_of_two() || page_size < align_of::<usize>() {
            return Err(FastsysError::InvalidArgument(
                "page size must be a supported power of two",
            ));
        }
        if base.get() % page_size as u64 != 0 || length % page_size != 0 {
            return Err(FastsysError::InvalidArgument(
                "guest RAM base and length must be page aligned",
            ));
        }
        let range = GuestRange::new(base, length as u64)?;
        let layout = Layout::from_size_align(length, page_size)
            .map_err(|_| FastsysError::InvalidArgument("invalid host allocation layout"))?;
        // SAFETY: layout has non-zero size, power-of-two alignment, and size no greater than
        // isize::MAX. The allocator returns a unique allocation or null. This value owns it
        // and Drop deallocates it with the same layout; no pointer escapes this module.
        let raw = unsafe { alloc_zeroed(layout) };
        let ptr = NonNull::new(raw).ok_or(FastsysError::AllocationFailed)?;
        Ok(Self {
            range,
            page_size,
            layout,
            ptr,
        })
    }

    /// Returns the guest physical range.
    pub const fn guest_range(&self) -> GuestRange {
        self.range
    }
    /// Returns host page size used for allocation alignment.
    pub const fn page_size(&self) -> usize {
        self.page_size
    }
    /// Returns allocated byte count.
    pub const fn len(&self) -> usize {
        self.layout.size()
    }
    /// Returns true if the region has no bytes.
    pub const fn is_empty(&self) -> bool {
        self.layout.size() == 0
    }

    fn offset(&self, address: GuestAddress, len: usize) -> Result<usize, FastsysError> {
        if len == 0 {
            return Ok(0);
        }
        let range = GuestRange::new(address, len as u64)?;
        if !self.range.contains_range(range) {
            return Err(FastsysError::AddressUnmapped);
        }
        usize::try_from(
            address
                .get()
                .checked_sub(self.range.start().get())
                .ok_or(FastsysError::AddressUnmapped)?,
        )
        .map_err(|_| FastsysError::AddressOverflow)
    }

    /// Copies guest bytes to a caller-owned output slice.
    pub fn read(&self, address: GuestAddress, output: &mut [u8]) -> Result<(), FastsysError> {
        if output.is_empty() {
            return Ok(());
        }
        let offset = self.offset(address, output.len())?;
        // SAFETY: offset() proves the source interval is within this initialized allocation.
        // output is caller-owned and cannot alias the private allocation because no pointer
        // escapes. The allocation was zeroed and all subsequent writes are range checked.
        unsafe {
            ptr::copy_nonoverlapping(
                self.ptr.as_ptr().add(offset),
                output.as_mut_ptr(),
                output.len(),
            );
        }
        Ok(())
    }

    /// Copies caller bytes into guest RAM.
    pub fn write(&mut self, address: GuestAddress, input: &[u8]) -> Result<(), FastsysError> {
        if input.is_empty() {
            return Ok(());
        }
        let offset = self.offset(address, input.len())?;
        // SAFETY: offset() proves the destination is inside this uniquely owned allocation.
        // &mut self excludes safe concurrent access and the caller's input cannot alias it.
        unsafe {
            ptr::copy_nonoverlapping(input.as_ptr(), self.ptr.as_ptr().add(offset), input.len());
        }
        Ok(())
    }
}

impl Drop for AlignedRegion {
    fn drop(&mut self) {
        // SAFETY: ptr was allocated by alloc_zeroed with this exact Layout. This value is the
        // unique owner, is not Clone, and exposes no pointer; this is the matching deallocation.
        unsafe {
            dealloc(self.ptr.as_ptr(), self.layout);
        }
    }
}

/// Owns disjoint guest RAM regions.
pub struct GuestMemory {
    regions: BTreeMap<u64, AlignedRegion>,
}

impl GuestMemory {
    /// Creates an empty guest memory map.
    pub fn new() -> Self {
        Self {
            regions: BTreeMap::new(),
        }
    }

    /// Allocates and registers a page-aligned region, rejecting overlaps.
    pub fn register_region(
        &mut self,
        base: GuestAddress,
        length: usize,
        page_size: usize,
    ) -> Result<(), FastsysError> {
        let region = AlignedRegion::new(base, length, page_size)?;
        let range = region.guest_range();
        if let Some((_, previous)) = self.regions.range(..=base.get()).next_back() {
            if previous.guest_range().overlaps(range) {
                return Err(FastsysError::RegionOverlap);
            }
        }
        if let Some((_, next)) = self.regions.range(base.get()..).next() {
            if next.guest_range().overlaps(range) {
                return Err(FastsysError::RegionOverlap);
            }
        }
        self.regions.insert(base.get(), region);
        Ok(())
    }

    /// Returns registered region count.
    pub fn region_count(&self) -> usize {
        self.regions.len()
    }

    /// Checks whether a complete non-empty range lies in one RAM region.
    pub fn validate_range(&self, address: GuestAddress, length: usize) -> Result<(), FastsysError> {
        if length == 0 {
            return Ok(());
        }
        self.find_region_key(address, length).map(|_| ())
    }

    /// Reads one guest RAM range; crossing region boundaries is rejected.
    pub fn read(&self, address: GuestAddress, output: &mut [u8]) -> Result<(), FastsysError> {
        if output.is_empty() {
            return Ok(());
        }
        self.find_region(address, output.len())?
            .read(address, output)
    }

    /// Writes one guest RAM range; crossing region boundaries is rejected.
    pub fn write(&mut self, address: GuestAddress, input: &[u8]) -> Result<(), FastsysError> {
        if input.is_empty() {
            return Ok(());
        }
        let key = self.find_region_key(address, input.len())?;
        self.regions
            .get_mut(&key)
            .ok_or(FastsysError::AddressUnmapped)?
            .write(address, input)
    }

    fn find_region(
        &self,
        address: GuestAddress,
        len: usize,
    ) -> Result<&AlignedRegion, FastsysError> {
        let key = self.find_region_key(address, len)?;
        self.regions.get(&key).ok_or(FastsysError::AddressUnmapped)
    }

    fn find_region_key(&self, address: GuestAddress, len: usize) -> Result<u64, FastsysError> {
        let requested = GuestRange::new(address, len as u64)?;
        let (&base, region) = self
            .regions
            .range(..=address.get())
            .next_back()
            .ok_or(FastsysError::AddressUnmapped)?;
        if region.guest_range().contains_range(requested) {
            Ok(base)
        } else {
            Err(FastsysError::AddressUnmapped)
        }
    }
}

impl Default for GuestMemory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backing_is_page_aligned_and_round_trips() {
        let mut memory = GuestMemory::new();
        memory
            .register_region(GuestAddress::new(0x20_0000), 0x4000, 0x1000)
            .unwrap();
        let source = [0x5au8; 16];
        memory.write(GuestAddress::new(0x20_1000), &source).unwrap();
        let mut destination = [0u8; 16];
        memory
            .read(GuestAddress::new(0x20_1000), &mut destination)
            .unwrap();
        assert_eq!(source, destination);
    }

    #[test]
    fn rejects_overlapping_regions_and_cross_region_access() {
        let mut memory = GuestMemory::new();
        memory
            .register_region(GuestAddress::new(0x1000), 0x1000, 0x1000)
            .unwrap();
        assert_eq!(
            memory.register_region(GuestAddress::new(0x1000), 0x1000, 0x1000),
            Err(FastsysError::RegionOverlap)
        );
        memory
            .register_region(GuestAddress::new(0x3000), 0x1000, 0x1000)
            .unwrap();
        assert_eq!(
            memory.read(GuestAddress::new(0x1fff), &mut [0u8; 2]),
            Err(FastsysError::AddressUnmapped)
        );
    }

    #[test]
    fn rejects_overflow_before_host_access() {
        let mut memory = GuestMemory::new();
        memory
            .register_region(GuestAddress::new(0x1000), 0x1000, 0x1000)
            .unwrap();
        assert_eq!(
            memory.read(GuestAddress::new(u64::MAX - 3), &mut [0u8; 8]),
            Err(FastsysError::AddressOverflow)
        );
    }
}
