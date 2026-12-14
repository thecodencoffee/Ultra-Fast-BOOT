//! Input and audio event validation.
//!
//! Platform audio and native input adapters are separate platform work. This
//! crate provides bounded event types and validates embedder payloads.

use fastsys_types::FastsysError;

/// Input event emitted by the embedder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputEvent {
    /// Stable device-local event code.
    pub code: u16,
    /// Event value, interpreted by the negotiated input device.
    pub value: i32,
    /// Monotonic timestamp in nanoseconds.
    pub timestamp_ns: u64,
}

/// Validates an input event before it enters the fixed-capacity delivery queue.
pub fn validate_input_event(event: InputEvent) -> Result<(), FastsysError> {
    if event.code == 0 {
        return Err(FastsysError::InvalidArgument(
            "input event code must be non-zero",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_input_event_code() {
        assert!(
            validate_input_event(InputEvent {
                code: 1,
                value: 0,
                timestamp_ns: 9
            })
            .is_ok()
        );
        assert!(
            validate_input_event(InputEvent {
                code: 0,
                value: 0,
                timestamp_ns: 9
            })
            .is_err()
        );
    }
}
