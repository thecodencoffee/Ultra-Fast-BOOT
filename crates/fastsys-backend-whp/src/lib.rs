//! Windows Hypervisor Platform capability gate.
//!
//! WHP partition creation and vCPU execution are not implemented here yet.
//! The module rejects startup rather than manufacturing a successful VM.

use fastsys_types::{BackendCapabilities, FastsysError};

/// Reports that WHP execution is not yet available in this build.
pub fn probe() -> Result<BackendCapabilities, FastsysError> {
    Err(FastsysError::BackendUnavailable {
        backend: "whp",
        reason: "partition_backend_not_implemented",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_explicitly_unavailable_until_partition_backend_exists() {
        assert!(probe().is_err());
    }
}
