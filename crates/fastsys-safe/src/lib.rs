//! Safe Rust API availability surface.
//!
//! Safe VM construction is exposed only after the core engine and FFI handle
//! lifetime rules are complete.

use fastsys_types::FastsysError;

/// Reports that no safe engine constructor is available yet.
pub fn ensure_runtime_available() -> Result<(), FastsysError> {
    Err(FastsysError::Unsupported(
        "safe VM runtime is not yet available",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_claim_a_runtime_that_is_not_implemented() {
        assert!(ensure_runtime_available().is_err());
    }
}
