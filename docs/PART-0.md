# Part 0: Architecture Baseline

This part is the design contract for the fastsys workspace. It contains no runtime implementation. Performance figures are budgets, not measured results.

## Product and target contract

The product name is Ultra Fast BOOT and the Rust library name is fastsys. The initial guest contract is a Linux guest on x86-64 or AArch64. Host backends are KVM on Linux, KVM only where explicitly accessible on Android, Android Virtualization Framework only through an authorized AVF deployment path, and Windows Hypervisor Platform on Windows. An ordinary Android application must not assume it can open /dev/kvm.

Cold boot is measured from the embedder's start call to the first guest application frame that has been presented and has demonstrated responsiveness to input. Snapshot restore is measured from the restore call to the first guest instruction and to the first interactive frame. Warm restore uses a snapshot taken after the target application has launched and reached its ready state. Budgets are stated in boot-timeline.md, and are not benchmark claims.

## Workspace map

The workspace is split into foundational type and protocol crates, a host abstraction layer, platform-specific hypervisor backends, memory/storage/network/device and graphics subsystems, snapshot and paging support, resource governance, guest agent, core orchestration, and FFI/safe wrappers. Each crate manifest is placed below crates/<crate-name>/Cargo.toml.

## Dependency graph

Foundational direction is fastsys-types to fastsys-protocol to fastsys-hal interfaces, while implementation crates depend downward on shared types and interfaces. The KVM, WHP, and AVF backend crates implement HAL interfaces and do not depend on core. fastsys-core is the composition root and depends on subsystem crates; fastsys-ffi depends on core and the safe wrapper. Backend crates may depend on HAL, types, and memory but not core. No lower-level crate may depend on a higher-level crate. The intended ordering is types; protocol; HAL and memory; storage/network; VirtIO/GPU; snapshot; pager/resource; platform backends and media; guest agent; core; FFI; safe wrapper. Any edge against this ordering is rejected by a manifest graph check.

## Lifecycle state machine

States: Created, Configured, Booting, Running, Paused, Snapshotting, Restoring, Stopping, and Stopped.

Create succeeds into Created. Valid configuration moves Created to Configured. Start moves Configured to Booting. First successful guest run and device initialization move Booting to Running. A pause request moves Running to Paused only after all vCPU threads acknowledge the barrier. Resume moves Paused to Running. Snapshot moves Paused to Snapshotting after devices and timers are quiesced. Durable snapshot completion returns Snapshotting to Paused. Restore constructs a new object in Restoring; successful checksum and compatibility checks move it to Paused. Shutdown moves any nonterminal state to Stopping, and completed worker and handle teardown moves Stopping to Stopped.

Forbidden transitions return typed errors: starting outside Configured returns InvalidState; snapshotting without a completed pause barrier returns QuiesceRequired; resuming outside Paused returns InvalidState; restarting Stopped returns AlreadyStopped; restore compatibility failure returns SnapshotIncompatible without publishing partially restored state. The lifecycle coordinator thread serializes transitions. vCPU threads report events and acknowledge barriers, but do not mutate lifecycle state. Device workers may signal completion or faults but cannot independently start, pause, or stop the VM.

## Concurrency contract

The implementation uses fixed-capacity queues and startup-reserved pools for hot paths. Each queue declares SPSC or MPSC topology. Producer payload writes happen before a Release publication of the producer index; consumer observes it with Acquire before reading payload. Consumer slot release is published with Release and observed by producer with Acquire before reuse. Relaxed operations are limited to independent counters. Linux and Android wakeups use eventfd where permitted; Windows uses event objects or WaitOnAddress with a condition protocol. No blocking mutex, unbounded allocation, or general-purpose async executor is permitted in vCPU, interrupt, virtqueue, or page-fault paths.

Lifecycle state is written by the coordinator. Per-vCPU state is written by its owning thread and read after a stop acknowledgement. Virtqueue indices are owned according to the split-ring protocol. Snapshot buffers are written after quiesce. Graphics resources remain alive while guest, renderer, or presentation references exist. Pager page states use a per-page synchronization protocol. Zero-copy wire structures use fixed-width integers, explicit byte order, explicit reserved bytes and compile-time size/alignment assertions. Native pointers, Rust enums, and usize are prohibited from serialized wire structs.

A producer writes the payload then publishes the write index with Release. The consumer loads the write index with Acquire before reading the payload. After consumption, the consumer publishes the read index with Release; the producer observes it with Acquire before reusing the slot. Weaker ordering could expose an index without the associated payload or release. Sequential consistency adds global ordering unnecessary for this ownership protocol.

## Security model

Treat guest-controlled addresses, queue descriptors, indices, lengths, command streams, vsock traffic, and snapshot contents as hostile. Validate address arithmetic with checked operations before mapping or copying. Bound descriptor traversal by queue size and detect cycles. Apply per-VM memory, vCPU, queue depth, file size, graphics allocation, and network rate limits. Verify snapshot checksums and compatibility before guest execution. Keep guest graphics parsing behind a narrow interface and isolate the renderer process where supported.

Platform constraints and fallbacks are in platform-constraints.md. Security controls are detailed in security-model.md. The phase timing contract is in boot-timeline.md.

## Ordered implementation inventory

1. crates/fastsys-types/src/lib.rs — shared typed identifiers, errors, architecture and capability data.
2. crates/fastsys-protocol/src/lib.rs — stable guest-host wire protocol and fixed-layout messages.
3. crates/fastsys-hal/src/lib.rs — backend traits for VM, memory, vCPU, register, and interrupt operations.
4. crates/fastsys-memory/src/lib.rs — owned guest memory regions and checked address translation.
5. crates/fastsys-storage/src/lib.rs — immutable base image, overlay and content integrity interfaces.
6. crates/fastsys-net/src/lib.rs — bounded user-mode network data plane.
7. crates/fastsys-virtio/src/lib.rs — transport, queue parser, and device framework.
8. crates/fastsys-gpu/src/lib.rs — graphics resource, command, fence and presentation abstractions.
9. crates/fastsys-snapshot/src/lib.rs — versioned snapshot codec and consistency capture.
10. crates/fastsys-pager/src/lib.rs — page state machine, restore faults and read-ahead.
11. crates/fastsys-resource/src/lib.rs — memory pressure, balloon and CPU parking policies.
12. crates/fastsys-backend-kvm/src/lib.rs — Linux/eligible Android KVM backend.
13. crates/fastsys-backend-whp/src/lib.rs — Windows Hypervisor Platform backend.
14. crates/fastsys-backend-avf/src/lib.rs — Android AVF integration boundary and capability reporting.
15. crates/fastsys-media/src/lib.rs — input and audio host integration.
16. crates/fastsys-agent/src/main.rs — guest-side command and readiness agent.
17. crates/fastsys-core/src/lib.rs — lifecycle coordinator and composition root.
18. crates/fastsys-ffi/src/lib.rs — panic-contained C ABI and opaque generational handle table.
19. crates/fastsys-safe/src/lib.rs — safe Rust wrapper over the public FFI/API boundary.

Each implementation part must introduce an Algorithm Note before code and a Verification Note after code. Every unsafe block requires explicit invariants, the component responsible for maintaining them, and soundness reasoning.
