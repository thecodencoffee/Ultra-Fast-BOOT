//! Shared, platform-neutral types for the fastsys virtual-machine runtime.
//!
//! This crate contains no operating-system handles or raw host pointers.

use thiserror::Error;

/// A typed failure returned by fastsys libraries.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FastsysError {
    /// An input supplied by the embedder or another host component is invalid.
    #[error("invalid argument: {0}")]
    InvalidArgument(&'static str),
    /// Address or length arithmetic overflowed.
    #[error("guest address arithmetic overflow")]
    AddressOverflow,
    /// A guest range is not backed by registered memory.
    #[error("guest address range is not mapped")]
    AddressUnmapped,
    /// Guest RAM regions overlap.
    #[error("guest memory region overlaps an existing region")]
    RegionOverlap,
    /// Host memory allocation failed.
    #[error("host memory allocation failed")]
    AllocationFailed,
    /// An operation is invalid in the current lifecycle state.
    #[error("operation is invalid in the current VM state")]
    InvalidState,
    /// Snapshotting requires a completed quiesce barrier.
    #[error("snapshot operation requires a completed quiesce barrier")]
    QuiesceRequired,
    /// The VM is already stopped.
    #[error("VM is already stopped")]
    AlreadyStopped,
    /// A selected backend is unavailable.
    #[error("backend {backend} is unavailable: {reason}")]
    BackendUnavailable {
        /// Backend identifier.
        backend: &'static str,
        /// Stable reason code.
        reason: &'static str,
    },
    /// Snapshot format or contents are incompatible.
    #[error("snapshot is incompatible: {0}")]
    SnapshotIncompatible(&'static str),
    /// Guest-controlled input is malformed.
    #[error("malformed guest input: {0}")]
    MalformedGuestInput(&'static str),
    /// Fixed-capacity queue is full.
    #[error("queue is full")]
    QueueFull,
    /// Requested feature is unsupported.
    #[error("feature is unsupported: {0}")]
    Unsupported(&'static str),
}

/// CPU architecture used by the guest execution contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Architecture {
    /// 64-bit x86.
    X86_64 = 1,
    /// 64-bit ARM.
    Aarch64 = 2,
}

/// Guest physical address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct GuestAddress(u64);

impl GuestAddress {
    /// Constructs a guest address.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }
    /// Returns the numeric address.
    pub const fn get(self) -> u64 {
        self.0
    }
    /// Adds an offset without wrapping.
    pub fn checked_add(self, offset: u64) -> Result<Self, FastsysError> {
        self.0
            .checked_add(offset)
            .map(Self)
            .ok_or(FastsysError::AddressOverflow)
    }
}

/// Non-empty half-open guest physical range [start, end).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GuestRange {
    start: GuestAddress,
    end_exclusive: GuestAddress,
}

impl GuestRange {
    /// Creates a non-empty range and checks overflow.
    pub fn new(start: GuestAddress, length: u64) -> Result<Self, FastsysError> {
        if length == 0 {
            return Err(FastsysError::InvalidArgument(
                "guest range length must be non-zero",
            ));
        }
        Ok(Self {
            start,
            end_exclusive: start.checked_add(length)?,
        })
    }
    /// Returns the first address.
    pub const fn start(self) -> GuestAddress {
        self.start
    }
    /// Returns the exclusive end.
    pub const fn end_exclusive(self) -> GuestAddress {
        self.end_exclusive
    }
    /// Returns byte length.
    pub const fn len(self) -> u64 {
        self.end_exclusive.0 - self.start.0
    }
    /// Tests address membership.
    pub const fn contains(self, address: GuestAddress) -> bool {
        address.0 >= self.start.0 && address.0 < self.end_exclusive.0
    }
    /// Tests full range containment.
    pub const fn contains_range(self, other: Self) -> bool {
        other.start.0 >= self.start.0 && other.end_exclusive.0 <= self.end_exclusive.0
    }
    /// Tests overlap of two half-open ranges.
    pub const fn overlaps(self, other: Self) -> bool {
        self.start.0 < other.end_exclusive.0 && other.start.0 < self.end_exclusive.0
    }
}

/// Lifecycle states of a VM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum VmState {
    /// Object allocated.
    Created = 0,
    /// Configuration validated.
    Configured = 1,
    /// Guest boot initialization.
    Booting = 2,
    /// Guest executing.
    Running = 3,
    /// vCPUs stopped at a barrier.
    Paused = 4,
    /// State being captured.
    Snapshotting = 5,
    /// Snapshot state being installed.
    Restoring = 6,
    /// Teardown in progress.
    Stopping = 7,
    /// Resources released.
    Stopped = 8,
}

/// Capabilities discovered by probing a host backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackendCapabilities {
    /// Hardware virtualization is usable.
    pub hardware_virtualization: bool,
    /// Huge pages are available.
    pub huge_pages: bool,
    /// Missing-page notifications are available.
    pub demand_paging: bool,
    /// Native external-memory presentation is available.
    pub zero_copy_graphics: bool,
    /// Backend can provide a process isolation boundary.
    pub process_isolation: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_is_half_open_and_overflow_checked() {
        let r = GuestRange::new(GuestAddress::new(0x1000), 0x1000).unwrap();
        assert!(r.contains(GuestAddress::new(0x1fff)));
        assert!(!r.contains(GuestAddress::new(0x2000)));
        assert!(GuestRange::new(GuestAddress::new(u64::MAX - 3), 8).is_err());
    }

    #[test]
    fn adjacent_ranges_do_not_overlap() {
        let a = GuestRange::new(GuestAddress::new(0x1000), 0x1000).unwrap();
        let b = GuestRange::new(GuestAddress::new(0x2000), 0x1000).unwrap();
        assert!(!a.overlaps(b));
    }
}
