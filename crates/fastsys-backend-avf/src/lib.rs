//! Android Virtualization Framework capability gate.
//!
//! AVF integration requires the system virtualization service and supported
//! deployment permissions. This crate reports unavailable until that adapter
//! is implemented; ordinary application KVM access is not assumed.

use fastsys_types::{BackendCapabilities, FastsysError};

/// Reports AVF as unavailable until the Android API adapter is present.
pub fn probe() -> Result<BackendCapabilities, FastsysError> {
    Err(FastsysError::BackendUnavailable {
        backend: "android-virtualization-framework",
        reason: "avf_adapter_not_implemented",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_does_not_claim_android_virtualization() {
        assert!(probe().is_err());
    }
}
