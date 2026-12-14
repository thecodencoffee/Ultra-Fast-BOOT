//! GPU capability declarations and validated resource constraints.
//!
//! This crate does not claim zero-copy presentation until a platform renderer
//! can prove that an export/import path is active.

use fastsys_types::FastsysError;

/// GPU presentation path negotiated with the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationPath {
    /// No graphics presentation path is available.
    Unavailable,
    /// Shared-memory framebuffer requiring host-side copies.
    SharedMemory,
    /// Native external-memory presentation on a compatible driver.
    ExternalMemory,
}

/// Validates a guest-provided texture extent before resource allocation.
pub fn validate_texture_extent(
    width: u32,
    height: u32,
    bytes_per_pixel: u8,
    limit: u64,
) -> Result<u64, FastsysError> {
    if width == 0 || height == 0 || bytes_per_pixel == 0 {
        return Err(FastsysError::InvalidArgument(
            "texture dimensions and pixel size must be non-zero",
        ));
    }
    let bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(u64::from(bytes_per_pixel)))
        .ok_or(FastsysError::AddressOverflow)?;
    if bytes > limit {
        return Err(FastsysError::InvalidArgument(
            "texture exceeds configured GPU memory limit",
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_texture_size_with_checked_arithmetic() {
        assert_eq!(
            validate_texture_extent(1920, 1080, 4, 16_000_000),
            Ok(8_294_400)
        );
    }

    #[test]
    fn rejects_zero_dimensions_and_limit_excess() {
        assert!(validate_texture_extent(0, 1, 4, u64::MAX).is_err());
        assert!(validate_texture_extent(4096, 4096, 4, 1_000).is_err());
        assert!(validate_texture_extent(u32::MAX, u32::MAX, u8::MAX, u64::MAX).is_err());
    }
}
