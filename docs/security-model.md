# Security Model

The guest is untrusted code. The host must assume guest-controlled input is malformed or adversarial.

## Threats and required defenses

**Malformed virtqueue descriptors:** validate descriptor index, chain length, indirect table bounds, flags, address range and checked length arithmetic. Reject cycles and chains longer than queue capacity. Convert malformed descriptors into a device error, never a panic or unchecked host pointer.

**Out-of-range guest addresses:** guest physical addresses are translated only through registered guest RAM regions or explicit device mappings. Use checked addition for address plus length, reject overflow, and validate the complete range before read, write, DMA or page mapping.

**Hostile graphics commands:** graphics commands cross a narrow validation/FFI boundary. Bound command size, resource count, dimensions and memory consumption. Prefer a separate renderer process where supported. Driver crashes or device loss are contained and surfaced as typed renderer failures; do not assume GPU drivers are safe.

**Vsock floods:** enforce per-VM connection, buffer, credit, message-size and rate limits. Apply backpressure rather than unbounded allocation. Shutdown cancels pending work and waits for transport workers to stop before releasing their buffers.

**Tampered snapshots:** verify header and chunk checksums before restore, validate format version, architecture, CPU feature requirements, device set and resource limits, and refuse incompatible state. A failed checksum must never yield a runnable machine. Authenticated snapshot signatures may be used where the producer trust model requires them.

**Resource exhaustion:** cap guest RAM, vCPU count, queue depth, GPU memory, overlay growth, snapshot size, page-fault concurrency and network throughput. The resource governor must preserve a host reserve and shed guest resources or stop the VM when the configured hard limit is exceeded.

## Host containment

On Linux, use seccomp after required device handles and worker setup are complete. The filter must be derived from the syscall set actually required by each process and tested against supported kernels. Keep privileged setup outside the guest-facing worker where possible.

On Windows, use a restricted token and job object with explicit memory/process limits where the API permits. WHP and graphics APIs may require capabilities incompatible with some restrictions; report which containment mechanisms are active rather than asserting complete isolation.

On Android, application sandboxing and AVF isolation are distinct. Ordinary apps remain under Android app sandbox and SELinux policy. A privileged vendor route must document its elevated authority and must not present it as ordinary-app support. AVF isolation is used only through the platform's supported lifecycle and policy.

## Failure discipline

Any host-controlled parser, state decoder, queue traversal, snapshot loader and FFI entry point must return typed errors on invalid input. No guest-controlled value may reach unchecked indexing, unchecked pointer arithmetic, panic-prone conversion or an unbounded allocation. Unsafe Rust requires a local safety comment identifying invariants, the component that maintains them, and the proof obligation for the operation.
