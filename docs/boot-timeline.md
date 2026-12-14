# Boot and Restore Performance Budgets

**Part:** 0  
**Date:** 2026-12-14  
**Status:** Target budgets for acceptance workload; not measured claims.

## Measurement contract

Use a monotonic host clock. T0 is entry into the embedder start or restore call. T_instruction is the first confirmed guest instruction after the backend's first successful run entry. T_frame is the first target-application frame completed and presented through the embedder's native surface. T_interactive is the first presented frame followed by a guest-visible input event and application acknowledgement. Splash screens, boot logos, stale frames and unacknowledged frames do not qualify.

Reference host: x86-64 desktop with six modern CPU cores, 16 GiB RAM, NVMe storage, hardware virtualization enabled, and Vulkan-capable GPU. Record exact hardware, firmware, host OS build/kernel, graphics driver, guest kernel, root image hash, guest memory and vCPU count for every benchmark.

## Cold boot budget

Target: T_interactive under 10,000 ms.

- Host capability probe and VM construction: 0-250 ms.
- Guest RAM allocation and address-space registration: 0-450 ms.
- Direct kernel load, command line, memory map and device-tree/zero-page preparation: 0-350 ms.
- VirtIO and interrupt controller setup: 0-350 ms.
- First guest instruction: cumulative under 1,500 ms.
- Kernel and initramfs to guest agent readiness: cumulative under 5,500 ms.
- Application launch and target warm-up: cumulative under 8,500 ms.
- First interactive frame plus input acknowledgement: cumulative under 10,000 ms.

These are per-phase ceilings and must be revised against measured traces, not hidden by moving the endpoint.

## Snapshot restore budget

Target: first guest instruction under 1,000 ms; first interactive frame under 2,000 ms.

- Snapshot header, checksum and compatibility verification: 0-100 ms.
- Address-space reservation, vCPU and device reconstruction: 0-250 ms.
- Initial hot-page metadata and prefetch scheduling: 0-150 ms.
- Restore register/device state and first guest entry: cumulative under 1,000 ms.
- Demand-load critical hot pages and graphics resource rebind: cumulative under 1,500 ms.
- First interactive frame and input acknowledgement: cumulative under 2,000 ms.

The full RAM image must not be copied before guest entry.

## Warm restore budget

The warm path restores a snapshot taken after the target application is already running and has reached a declared ready state. Target remains under 1,000 ms to first guest instruction and under 2,000 ms to first interactive frame. Its first frame should show the restored application, not a boot or launcher screen. The page ordering file prioritizes pages recorded during the application's startup and immediately preceding its snapshot point.

## Benchmark acceptance

The harness must report p50 and p99 page-fault service time, time to first guest instruction, first frame presentation, input acknowledgement, RSS/committed memory, steady-state CPU utilization, and idle vCPU CPU usage. Report sample count and confidence intervals. A target is accepted only after repeated runs on a fully identified reference host and guest image. These budget numbers are not measurements.
