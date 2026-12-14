//! Hypervisor hardware abstraction interfaces.
//!
//! Core code uses these traits and does not call platform APIs directly.
use fastsys_types::{Architecture, BackendCapabilities, FastsysError, GuestRange};
use std::ptr::NonNull;

/// Direction of a guest MMIO operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MmioDirection {
    /// Read from a device.
    Read,
    /// Write to a device.
    Write,
}

/// Decoded vCPU exit event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcpuExit {
    /// Memory-mapped I/O transaction.
    Mmio {
        address: u64,
        length: u8,
        direction: MmioDirection,
        value: u64,
    },
    /// Port I/O transaction.
    PortIo {
        port: u16,
        length: u8,
        direction: MmioDirection,
        value: u32,
    },
    /// Guest halted.
    Halt,
    /// Guest requested shutdown.
    Shutdown,
    /// Guest hypercall.
    Hypercall { number: u64 },
    /// Exit could not be decoded.
    InternalError,
}

/// VM construction configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmConfig {
    /// Guest architecture.
    pub architecture: Architecture,
    /// Number of vCPUs.
    pub vcpu_count: u16,
    /// Guest memory ceiling in bytes.
    pub memory_limit_bytes: u64,
}

/// Guest memory mapping permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryFlags {
    /// Guest read permission.
    pub readable: bool,
    /// Guest write permission.
    pub writable: bool,
    /// Guest execute permission.
    pub executable: bool,
    /// Dirty logging is required.
    pub dirty_log: bool,
}

/// Backend factory and capability probe.
pub trait HypervisorBackend: Send + Sync {
    /// Returns stable backend name.
    fn name(&self) -> &'static str;
    /// Probes actual host capabilities.
    fn probe(&self) -> Result<BackendCapabilities, FastsysError>;
    /// Creates a VM or returns a typed error.
    fn create_vm(&self, config: VmConfig) -> Result<Box<dyn VirtualMachine>, FastsysError>;
}

/// One host hypervisor VM instance.
pub trait VirtualMachine: Send {
    /// Registers stable guest RAM backing.
    ///
    /// # Safety
    /// Caller guarantees host_address references at least guest_range.len() writable bytes,
    /// remains stable until unregister_memory or VM destruction, and is not registered under
    /// overlapping guest ranges. The memory manager owns the allocation; the coordinator owns
    /// registration lifetime. The backend validates alignment and platform constraints.
    unsafe fn register_memory(
        &mut self,
        guest_range: GuestRange,
        host_address: NonNull<u8>,
        flags: MemoryFlags,
    ) -> Result<(), FastsysError>;

    /// Unregisters an existing guest RAM range.
    fn unregister_memory(&mut self, guest_range: GuestRange) -> Result<(), FastsysError>;
    /// Creates one virtual CPU.
    fn create_vcpu(&mut self, id: u16) -> Result<Box<dyn VirtualCpu>, FastsysError>;
    /// Stops the VM.
    fn shutdown(&mut self) -> Result<(), FastsysError>;
}

/// One vCPU execution context.
pub trait VirtualCpu: Send {
    /// Enters the guest until a virtual exit occurs.
    fn run(&mut self) -> Result<VcpuExit, FastsysError>;
    /// Injects an interrupt vector.
    fn inject_interrupt(&mut self, vector: u32) -> Result<(), FastsysError>;
    /// Reads architecture-specific register state into a caller buffer.
    fn read_registers(&mut self, output: &mut [u8]) -> Result<usize, FastsysError>;
    /// Restores architecture-specific register state from a caller buffer.
    fn write_registers(&mut self, input: &[u8]) -> Result<(), FastsysError>;
}

/// Validates generic VM configuration before a backend-specific call.
pub fn validate_vm_config(config: VmConfig) -> Result<(), FastsysError> {
    if config.vcpu_count == 0 {
        return Err(FastsysError::InvalidArgument("vCPU count must be non-zero"));
    }
    if config.memory_limit_bytes == 0 {
        return Err(FastsysError::InvalidArgument(
            "guest memory limit must be non-zero",
        ));
    }
    match config.architecture {
        Architecture::X86_64 | Architecture::Aarch64 => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_vcpu_and_memory_limits() {
        let good = VmConfig {
            architecture: Architecture::X86_64,
            vcpu_count: 1,
            memory_limit_bytes: 4096,
        };
        assert!(validate_vm_config(good).is_ok());
        assert!(
            validate_vm_config(VmConfig {
                vcpu_count: 0,
                ..good
            })
            .is_err()
        );
        assert!(
            validate_vm_config(VmConfig {
                memory_limit_bytes: 0,
                ..good
            })
            .is_err()
        );
    }
}
