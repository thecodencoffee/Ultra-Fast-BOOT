//! Immutable guest base image metadata and sparse copy-on-write overlay.
use fastsys_types::FastsysError;
use std::collections::BTreeMap;

/// A verified immutable guest image descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseImage {
    digest: [u8; 32],
    bytes: Vec<u8>,
}

impl BaseImage {
    /// Constructs an image and calculates its BLAKE3 content digest.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, FastsysError> {
        if bytes.is_empty() {
            return Err(FastsysError::InvalidArgument(
                "base image must not be empty",
            ));
        }
        let digest = *blake3::hash(&bytes).as_bytes();
        Ok(Self { digest, bytes })
    }

    /// Returns the image content digest.
    pub const fn digest(&self) -> [u8; 32] {
        self.digest
    }

    /// Returns the immutable image size in bytes.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Returns true if the base image has no bytes.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Reads an image range with checked arithmetic.
    pub fn read(&self, offset: u64, output: &mut [u8]) -> Result<(), FastsysError> {
        let start = usize::try_from(offset).map_err(|_| FastsysError::AddressOverflow)?;
        let end = start
            .checked_add(output.len())
            .ok_or(FastsysError::AddressOverflow)?;
        let source = self
            .bytes
            .get(start..end)
            .ok_or(FastsysError::AddressUnmapped)?;
        output.copy_from_slice(source);
        Ok(())
    }
}

/// One sparse overlay block with per-byte validity tracking.
struct OverlayBlock {
    bytes: Box<[u8]>,
    valid: Box<[bool]>,
}

/// Sparse writable overlay. Unwritten bytes read through to the immutable base.
pub struct CowOverlay {
    block_size: usize,
    logical_size: u64,
    blocks: BTreeMap<u64, OverlayBlock>,
}

impl CowOverlay {
    /// Creates an empty overlay for a base image.
    pub fn new(base_size: u64, block_size: usize) -> Result<Self, FastsysError> {
        if base_size == 0 {
            return Err(FastsysError::InvalidArgument(
                "base image size must be non-zero",
            ));
        }
        if block_size < 512 || !block_size.is_power_of_two() {
            return Err(FastsysError::InvalidArgument(
                "overlay block size must be a power of two >= 512",
            ));
        }
        Ok(Self {
            block_size,
            logical_size: base_size,
            blocks: BTreeMap::new(),
        })
    }

    /// Writes bytes into the overlay, preserving untouched base blocks.
    pub fn write(&mut self, offset: u64, input: &[u8]) -> Result<(), FastsysError> {
        if input.is_empty() {
            return Ok(());
        }
        let end = offset
            .checked_add(input.len() as u64)
            .ok_or(FastsysError::AddressOverflow)?;
        let first = offset / self.block_size as u64;
        let last = (end - 1) / self.block_size as u64;
        for block_index in first..=last {
            let block_start = block_index * self.block_size as u64;
            let src_start = offset.max(block_start);
            let src_end = end.min(block_start + self.block_size as u64);
            let in_start = (src_start - offset) as usize;
            let in_end = (src_end - offset) as usize;
            let within_start = (src_start - block_start) as usize;
            let block = self
                .blocks
                .entry(block_index)
                .or_insert_with(|| OverlayBlock {
                    bytes: vec![0u8; self.block_size].into_boxed_slice(),
                    valid: vec![false; self.block_size].into_boxed_slice(),
                });
            let within_end = within_start + (in_end - in_start);
            block.bytes[within_start..within_end].copy_from_slice(&input[in_start..in_end]);
            block.valid[within_start..within_end].fill(true);
        }
        self.logical_size = self.logical_size.max(end);
        Ok(())
    }

    /// Reads bytes from overlay blocks or the immutable base image.
    pub fn read(
        &self,
        base: &BaseImage,
        offset: u64,
        output: &mut [u8],
    ) -> Result<(), FastsysError> {
        if output.is_empty() {
            return Ok(());
        }
        let end = offset
            .checked_add(output.len() as u64)
            .ok_or(FastsysError::AddressOverflow)?;
        if end > self.logical_size {
            return Err(FastsysError::AddressUnmapped);
        }
        let mut cursor = 0usize;
        while cursor < output.len() {
            let absolute = offset + cursor as u64;
            let block_index = absolute / self.block_size as u64;
            let within = (absolute % self.block_size as u64) as usize;
            let count = (self.block_size - within).min(output.len() - cursor);
            if let Some(block) = self.blocks.get(&block_index) {
                for index in 0..count {
                    if block.valid[within + index] {
                        output[cursor + index] = block.bytes[within + index];
                    } else {
                        base.read(
                            absolute + index as u64,
                            &mut output[cursor + index..cursor + index + 1],
                        )?;
                    }
                }
            } else {
                base.read(absolute, &mut output[cursor..cursor + count])?;
            }
            cursor += count;
        }
        Ok(())
    }

    /// Returns the number of blocks modified in this overlay.
    pub fn modified_block_count(&self) -> usize {
        self.blocks.len()
    }

    /// Returns current logical image size.
    pub const fn logical_size(&self) -> u64 {
        self.logical_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_reads_through_and_overrides_only_modified_bytes() {
        let base = BaseImage::from_bytes((0..4096).map(|v| (v % 251) as u8).collect()).unwrap();
        let mut overlay = CowOverlay::new(base.len() as u64, 512).unwrap();
        let patch = [0xa5; 8];
        overlay.write(510, &patch).unwrap();
        let mut out = [0; 12];
        overlay.read(&base, 508, &mut out).unwrap();
        assert_eq!(&out[2..10], &patch);
        assert_eq!(out[0], base.bytes[508]);
        assert_eq!(out[10], base.bytes[518]);
        assert_eq!(overlay.modified_block_count(), 2);
    }

    #[test]
    fn rejects_reads_past_logical_end_and_overflow() {
        let base = BaseImage::from_bytes(vec![1; 1024]).unwrap();
        let overlay = CowOverlay::new(1024, 512).unwrap();
        assert_eq!(
            overlay.read(&base, 1020, &mut [0; 8]),
            Err(FastsysError::AddressUnmapped)
        );
        assert_eq!(
            CowOverlay::new(1024, 512)
                .unwrap()
                .write(u64::MAX - 1, &[1; 8]),
            Err(FastsysError::AddressOverflow)
        );
    }

    #[test]
    fn base_digest_is_stable() {
        let a = BaseImage::from_bytes(vec![1, 2, 3]).unwrap();
        let b = BaseImage::from_bytes(vec![1, 2, 3]).unwrap();
        assert_eq!(a.digest(), b.digest());
    }
}
