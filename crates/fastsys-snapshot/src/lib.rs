//! Versioned snapshot header validation and integrity primitives.
use blake3::Hasher;
use fastsys_types::{Architecture, FastsysError};

/// Fixed snapshot magic bytes.
pub const SNAPSHOT_MAGIC: [u8; 8] = *b"FASTSYS1";
/// Version currently accepted by this crate.
pub const SNAPSHOT_VERSION: u16 = 1;

/// Required CPU features expressed as a stable bitset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuFeatureSet(pub u128);

/// Device identity recorded in a snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceIdentity {
    /// VirtIO device type identifier.
    pub device_type: u16,
    /// Device implementation version.
    pub version: u16,
}

/// Validated snapshot header metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotHeader {
    /// Magic identifying a fastsys snapshot.
    pub magic: [u8; 8],
    /// Snapshot format version.
    pub version: u16,
    /// Guest architecture.
    pub architecture: Architecture,
    /// Required guest-visible CPU feature bits.
    pub required_cpu_features: CpuFeatureSet,
    /// Base root image digest.
    pub root_image_digest: [u8; 32],
    /// Snapshot RAM image byte count.
    pub ram_size: u64,
    /// Device inventory.
    pub devices: Vec<DeviceIdentity>,
    /// Checksum of the canonical header payload.
    pub checksum: [u8; 32],
}

impl SnapshotHeader {
    /// Builds a header and calculates a checksum over its canonical encoding.
    pub fn new(
        architecture: Architecture,
        required_cpu_features: CpuFeatureSet,
        root_image_digest: [u8; 32],
        ram_size: u64,
        devices: Vec<DeviceIdentity>,
    ) -> Result<Self, FastsysError> {
        if ram_size == 0 {
            return Err(FastsysError::InvalidArgument(
                "snapshot RAM size must be non-zero",
            ));
        }
        let mut header = Self {
            magic: SNAPSHOT_MAGIC,
            version: SNAPSHOT_VERSION,
            architecture,
            required_cpu_features,
            root_image_digest,
            ram_size,
            devices,
            checksum: [0; 32],
        };
        header.checksum = header.calculate_checksum();
        Ok(header)
    }

    /// Validates magic, version, architecture, CPU feature subset and devices.
    pub fn validate_compatibility(
        &self,
        architecture: Architecture,
        available_cpu_features: CpuFeatureSet,
        devices: &[DeviceIdentity],
    ) -> Result<(), FastsysError> {
        if self.magic != SNAPSHOT_MAGIC {
            return Err(FastsysError::SnapshotIncompatible("invalid snapshot magic"));
        }
        if self.version != SNAPSHOT_VERSION {
            return Err(FastsysError::SnapshotIncompatible(
                "unsupported snapshot version",
            ));
        }
        if self.calculate_checksum() != self.checksum {
            return Err(FastsysError::SnapshotIncompatible(
                "snapshot header checksum mismatch",
            ));
        }
        if self.architecture != architecture {
            return Err(FastsysError::SnapshotIncompatible(
                "guest architecture differs",
            ));
        }
        if self.required_cpu_features.0 & !available_cpu_features.0 != 0 {
            return Err(FastsysError::SnapshotIncompatible(
                "host lacks required CPU features",
            ));
        }
        if self.devices != devices {
            return Err(FastsysError::SnapshotIncompatible(
                "device inventory differs",
            ));
        }
        Ok(())
    }

    fn calculate_checksum(&self) -> [u8; 32] {
        let mut hasher = Hasher::new();
        hasher.update(&self.magic);
        hasher.update(&self.version.to_le_bytes());
        hasher.update(&[self.architecture as u8]);
        hasher.update(&self.required_cpu_features.0.to_le_bytes());
        hasher.update(&self.root_image_digest);
        hasher.update(&self.ram_size.to_le_bytes());
        hasher.update(&(self.devices.len() as u32).to_le_bytes());
        for device in &self.devices {
            hasher.update(&device.device_type.to_le_bytes());
            hasher.update(&device.version.to_le_bytes());
        }
        *hasher.finalize().as_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header() -> SnapshotHeader {
        SnapshotHeader::new(
            Architecture::X86_64,
            CpuFeatureSet(0b101),
            [7; 32],
            64 * 1024 * 1024,
            vec![DeviceIdentity {
                device_type: 2,
                version: 1,
            }],
        )
        .unwrap()
    }

    #[test]
    fn validates_compatible_host_and_devices() {
        let h = header();
        assert!(
            h.validate_compatibility(
                Architecture::X86_64,
                CpuFeatureSet(0b111),
                &[DeviceIdentity {
                    device_type: 2,
                    version: 1
                }]
            )
            .is_ok()
        );
    }

    #[test]
    fn rejects_missing_cpu_features_wrong_arch_and_device_drift() {
        let h = header();
        assert!(
            h.validate_compatibility(
                Architecture::X86_64,
                CpuFeatureSet(0b001),
                &[DeviceIdentity {
                    device_type: 2,
                    version: 1
                }]
            )
            .is_err()
        );
        assert!(
            h.validate_compatibility(
                Architecture::Aarch64,
                CpuFeatureSet(0b111),
                &[DeviceIdentity {
                    device_type: 2,
                    version: 1
                }]
            )
            .is_err()
        );
        assert!(
            h.validate_compatibility(Architecture::X86_64, CpuFeatureSet(0b111), &[])
                .is_err()
        );
    }

    #[test]
    fn detects_header_tampering() {
        let mut h = header();
        h.ram_size += 4096;
        assert!(
            h.validate_compatibility(
                Architecture::X86_64,
                CpuFeatureSet(0b111),
                &[DeviceIdentity {
                    device_type: 2,
                    version: 1
                }]
            )
            .is_err()
        );
    }
}
