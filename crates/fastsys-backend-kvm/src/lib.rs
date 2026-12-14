//! Linux KVM backend capability gate.
//!
//! The concrete KVM ioctl backend is not implemented in this crate yet. This
//! module fails explicitly instead of pretending to create a virtual machine.

use fastsys_types::{BackendCapabilities, FastsysError};

/// Reports whether the KVM device can be opened by the current process.
pub fn probe() -> Result<BackendCapabilities, FastsysError> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let device = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/kvm")
            .map_err(|_| FastsysError::BackendUnavailable {
                backend: "kvm",
                reason: "device_missing_or_permission_denied",
            })?;
        drop(device);
        Err(FastsysError::Unsupported(
            "KVM VM creation backend is not implemented",
        ))
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        Err(FastsysError::BackendUnavailable {
            backend: "kvm",
            reason: "wrong_host_os",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_never_claims_vm_support_without_a_backend() {
        let result = probe();
        assert!(result.is_err());
    }
}
