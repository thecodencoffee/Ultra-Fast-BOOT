# fastsys architecture

**Product display name:** Ultra Fast BOOT  
**Engine/library name:** fastsys  
**Repository slug:** Ultra-Fast-BOOT  
**Architecture revision:** Part 0, 2026-12-14  
**Status:** Architecture baseline only. No runtime implementation is included in Part 0.

## 1. Scope and explicit interpretation

fastsys is an embeddable Rust virtual-machine runtime, not an end-user application. The embedder owns its application UI and native window. fastsys owns guest execution, guest memory, virtual devices, snapshot lifecycle, resource controls, and the C ABI.

The first supported guest contract is Linux on x86-64 and AArch64. This avoids claiming generic boot support for arbitrary operating systems, firmware, or guest architectures. Host support is separated from guest support: KVM on Linux, WHP on Windows, and an explicitly capability-gated Android integration route.

## 2. Reference machine and measurement contract

Reference machine for initial performance acceptance: x86-64 desktop with a recent six-core CPU, 16 GiB RAM, NVMe storage, hardware virtualization enabled, and a Vulkan-capable integrated or discrete GPU. Exact CPU model, kernel, Windows build, GPU driver, guest kernel, root image hash, workload, display mode, and firmware must be recorded by the benchmark harness before any target is claimed as achieved.

Cold boot means embedder start through first interactive application frame. Restore means restore call through first guest instruction and first interactive frame. Warm restore is measured from a snapshot captured after the target application has become ready. Budgets are targets rather than guarantees and vary by host, storage, driver, guest image, and security policy.

## 3. Crate responsibilities

- fastsys-types: shared identifiers, architecture enums, capabilities and typed errors.
- fastsys-protocol: explicitly sized guest/host protocol structures.
- fastsys-hal: backend traits consumed by core and implemented by backends.
- fastsys-memory: aligned guest memory ownership and checked address lookup.
- fastsys-storage: immutable root image, writable overlay and content integrity.
- fastsys-net: user-mode network interface and bounded packet processing.
- fastsys-virtio: transport, split virtqueue parsing and virtual devices.
- fastsys-gpu: GPU resources, command submission, synchronization and presentation abstraction.
- fastsys-snapshot: versioned state capture and compatibility validation.
- fastsys-pager: lazy page resolution and read-ahead.
- fastsys-resource: balloon policy, host pressure and vCPU parking.
- fastsys-backend-kvm: Linux KVM implementation, compiled only on Linux/Android targets.
- fastsys-backend-whp: Windows Hypervisor Platform implementation, compiled only on Windows.
- fastsys-backend-avf: Android AVF integration boundary and capability detection.
- fastsys-media: input/audio adapters for native host APIs.
- fastsys-agent: guest-side Rust agent.
- fastsys-core: lifecycle coordinator and component composition.
- fastsys-ffi: stable C ABI, panic boundary, opaque generational handles.
- fastsys-safe: ergonomic safe Rust wrapper.

## 4. Dependency direction and acyclicity

Foundational crates are below all subsystem crates. Backend crates depend on HAL, types, and memory interfaces; they do not depend on core. Core is the composition root and depends on subsystem interfaces. FFI depends on core; the safe Rust API depends on the FFI boundary. No backend may depend upward on core and no subsystem may depend on FFI.

This creates a directed acyclic graph when crates are arranged in these layers: types; protocol; HAL and memory; storage/network; VirtIO/GPU; snapshot; pager/resource; backends/media/agent; core; FFI; safe wrapper. Any proposed edge from a later layer to an earlier orchestration layer is rejected during review. The implementation gate is cargo metadata --no-deps plus a manifest-edge graph check.

## 5. VM lifecycle state machine

States: Created, Configured, Booting, Running, Paused, Snapshotting, Restoring, Stopping, Stopped.

Allowed transitions:
- Create succeeds -> Created.
- Valid configuration -> Created to Configured.
- Start -> Configured to Booting.
- First successful guest run and guest device initialization -> Booting to Running.
- Pause request after vCPU acknowledgements -> Running to Paused.
- Resume -> Paused to Running.
- Snapshot request after pause and device quiesce -> Paused to Snapshotting.
- Durable snapshot completion -> Snapshotting to Paused.
- Restore constructor -> Restoring; successful integrity/compatibility validation -> Paused.
- Shutdown/cancellation -> any nonterminal state to Stopping.
- Worker and handle teardown complete -> Stopping to Stopped.

Forbidden transitions have typed errors. Starting outside Configured returns InvalidState. Snapshotting without a pause barrier returns QuiesceRequired. Resuming outside Paused returns InvalidState. Restarting Stopped returns AlreadyStopped. Restore integrity or compatibility failure returns SnapshotRejected and does not publish a runnable VM.

The lifecycle coordinator thread serializes transitions. Each vCPU thread owns its own register/run loop and only reports events or acknowledges barriers. Device and pager threads may signal completion or faults but cannot independently mutate lifecycle state.

## 6. Concurrency and shared data ownership

Hot paths use fixed-capacity queues and startup-reserved pools. No general async executor, blocking mutex, garbage-collected runtime, or heap allocation after startup is permitted on vCPU, interrupt, virtqueue, or page-fault paths.

Each queue must declare SPSC or MPSC topology. Payload publication uses Release on producer index and Acquire on consumer observation. Consumer slot release uses Release and producer slot reuse uses Acquire. Relaxed ordering is permitted only for independent statistics. eventfd is the Linux/Android wake primitive where permitted; Windows uses event objects or WaitOnAddress with a sequence protocol.

Lifecycle state is written only by coordinator. Per-vCPU state is written by its owning thread and read after a stop acknowledgement. Virtqueue guest and host indices have separate ownership as specified by the device protocol. Snapshot serialization occurs only after quiesce. GPU resources remain alive while any guest, renderer, or presentation reference exists. Pager page state transitions are coordinated atomically or under a per-page ownership protocol.

Zero-copy wire structures use fixed-width integers, explicit endian encoding, explicit reserved bytes, fixed alignment, and compile-time size/alignment assertions. Native pointers, Rust enums, and usize are not serialized.

A producer reserves a free ring slot, writes the payload, and publishes the new write index with Release. The consumer loads the write index with Acquire, which guarantees it sees the payload before reading it. After consuming, the consumer publishes its read index with Release; a producer uses Acquire before reusing that slot. Weaker ordering would allow observing an index without the associated payload or slot release. Stronger sequential consistency would add global ordering not needed for this ownership protocol.

## 7. Build and cfg strategy

The workspace target gates backend source imports and platform API crates with cfg(target_os). KVM dependencies are declared only for Linux and Android targets. WHP and Windows graphics dependencies are declared only for Windows targets. Android AVF code is compiled only for Android and is runtime-capability gated. Generic core code sees only HAL traits and types.

No build may include KVM APIs in a Windows artifact or WHP APIs in Linux/Android artifacts. Unsupported target combinations must fail at compile time or report an explicit unsupported-host capability before allocating a VM.

## 8. Performance claim discipline

All cold boot claims reference the cold-boot timeline. Restore claims distinguish first guest instruction from first interactive frame. Warm restore is measured from a post-launch application snapshot. Documentation may state targets and budgets, but achieved is reserved for benchmark results with host, guest, and workload metadata.
