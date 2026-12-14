//! User-mode networking interfaces for fastsys.
//!
//! The initial implementation exposes typed capability and configuration
//! surfaces. Packet processing is added only when a concrete host adapter is
//! available; unsupported execution is reported rather than simulated.

use fastsys_types::FastsysError;

/// Network backend capability selected during host probing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkMode {
    /// No networking backend has been selected.
    Unavailable,
    /// A user-mode TCP/IP stack is available.
    UserModeStack,
}

/// Returns a typed error when network startup is requested before a backend is implemented.
pub fn require_network_backend(mode: NetworkMode) -> Result<(), FastsysError> {
    match mode {
        NetworkMode::UserModeStack => Ok(()),
        NetworkMode::Unavailable => Err(FastsysError::Unsupported("network backend unavailable")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_mode_is_not_reported_as_working() {
        assert_eq!(
            require_network_backend(NetworkMode::Unavailable),
            Err(FastsysError::Unsupported("network backend unavailable"))
        );
    }

    #[test]
    fn selected_mode_passes_capability_gate() {
        assert_eq!(require_network_backend(NetworkMode::UserModeStack), Ok(()));
    }
}
