//! Safe parsing primitives for guest-owned VirtIO split queues.
//!
//! Algorithm note: traversal starts at a checked head index, records visited
//! entries in a bounded bitmap, validates each next index before following it,
//! and stops only when NEXT is clear. The bitmap is O(queue_size) scratch space
//! and detects cycles in O(1) per descriptor; total traversal is O(chain_length).
//! This parser does not dereference guest addresses. The caller must validate
//! payload ranges through fastsys-memory before device access. Queue memory
//! synchronization remains the transport's responsibility.
//!
//! Invariants: returned indices are in range and unique; chain length cannot
//! exceed table size. Malformed indices, cycles, indirect descriptors, and
//! allocation failures return typed errors. Platform behavior is identical;
//! backends supply memory barriers and interrupt delivery.
//!
//! Verification note: unit tests cover valid chains, invalid heads and links,
//! cycles, and indirect descriptors. Property tests should generate arbitrary
//! descriptor graphs and assert successful outputs are unique and in range.
//! Fuzz target: parse_chain.

use fastsys_types::FastsysError;

/// Descriptor flag indicating that another descriptor follows.
pub const DESC_F_NEXT: u16 = 1;
/// Descriptor flag indicating an indirect descriptor table.
pub const DESC_F_INDIRECT: u16 = 4;

/// One decoded split-ring descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Descriptor {
    /// Guest physical address of the payload.
    pub address: u64,
    /// Payload length in bytes.
    pub length: u32,
    /// Descriptor flags.
    pub flags: u16,
    /// Next descriptor index.
    pub next: u16,
}

/// A validated descriptor chain in traversal order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptorChain {
    indices: Vec<u16>,
}

impl DescriptorChain {
    /// Returns descriptor indices in traversal order.
    pub fn indices(&self) -> &[u16] {
        &self.indices
    }
    /// Returns the number of descriptors.
    pub fn len(&self) -> usize {
        self.indices.len()
    }
    /// Returns whether the chain is empty.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

/// Validates a split-ring descriptor chain. Indirect descriptors are rejected
/// until their table has been copied and validated by a guest-memory adapter.
pub fn parse_chain(descriptors: &[Descriptor], head: u16) -> Result<DescriptorChain, FastsysError> {
    if descriptors.is_empty() {
        return Err(FastsysError::MalformedGuestInput(
            "descriptor table is empty",
        ));
    }
    let count = descriptors.len();
    let mut visited = Vec::new();
    visited
        .try_reserve_exact(count)
        .map_err(|_| FastsysError::AllocationFailed)?;
    visited.resize(count, false);
    let mut indices = Vec::new();
    indices
        .try_reserve_exact(count.min(32))
        .map_err(|_| FastsysError::AllocationFailed)?;
    let mut current = usize::from(head);

    loop {
        if current >= count {
            return Err(FastsysError::MalformedGuestInput(
                "descriptor index is outside the table",
            ));
        }
        if visited[current] {
            return Err(FastsysError::MalformedGuestInput(
                "descriptor chain contains a cycle",
            ));
        }
        if indices.len() == count {
            return Err(FastsysError::MalformedGuestInput(
                "descriptor chain exceeds queue size",
            ));
        }
        visited[current] = true;
        indices.push(current as u16);
        let descriptor = descriptors[current];
        if descriptor.flags & DESC_F_INDIRECT != 0 {
            return Err(FastsysError::Unsupported(
                "indirect descriptor expansion is not available",
            ));
        }
        if descriptor.flags & DESC_F_NEXT == 0 {
            break;
        }
        current = usize::from(descriptor.next);
    }
    Ok(DescriptorChain { indices })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn descriptor(next: u16, flags: u16) -> Descriptor {
        Descriptor {
            address: 0x1000,
            length: 16,
            flags,
            next,
        }
    }
    #[test]
    fn parses_valid_chain_in_order() {
        let table = [
            descriptor(1, DESC_F_NEXT),
            descriptor(2, DESC_F_NEXT),
            descriptor(0, 0),
        ];
        assert_eq!(parse_chain(&table, 0).unwrap().indices(), &[0, 1, 2]);
    }
    #[test]
    fn rejects_out_of_range_head_and_link() {
        let table = [descriptor(4, DESC_F_NEXT)];
        assert!(parse_chain(&table, 1).is_err());
        assert!(parse_chain(&table, 0).is_err());
    }
    #[test]
    fn rejects_cycles_and_indirect_descriptors() {
        let cycle = [descriptor(1, DESC_F_NEXT), descriptor(0, DESC_F_NEXT)];
        assert!(parse_chain(&cycle, 0).is_err());
        assert!(parse_chain(&[descriptor(0, DESC_F_INDIRECT)], 0).is_err());
    }
}
