//! C ABI availability and stable numeric error definitions.
//!
//! Exported lifecycle functions are not available until the engine handle
//! table is implemented. Keeping this crate target explicit allows workspace
//! metadata and crate-level tests to run.

/// Stable error code exposed by a future C ABI.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FastsysStatus {
    /// Operation completed successfully.
    Ok = 0,
    /// Operation is unavailable in this build.
    Unsupported = 1,
}

/// Returns the ABI version currently represented by this crate.
pub const fn abi_version() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_version_is_stable() {
        assert_eq!(abi_version(), 1);
        assert_eq!(FastsysStatus::Ok as i32, 0);
    }
}
