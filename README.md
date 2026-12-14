# Ultra Fast BOOT (`fastsys`)

**Ultra Fast BOOT** is the product name for `fastsys`, an embeddable Rust virtual-machine runtime designed for application and emulator developers.

> **Status: architecture baseline only.** The repository currently defines the architecture and workspace layout. It does not yet contain the runtime implementation, and no boot or restore performance target has been demonstrated.

## Part 0

Read [`docs/PART-0.md`](docs/PART-0.md) first. It indexes the architecture, platform constraints, security model, performance budgets, crate dependency graph, and all planned implementation files.

- [`docs/architecture.md`](docs/architecture.md)
- [`docs/platform-constraints.md`](docs/platform-constraints.md)
- [`docs/boot-timeline.md`](docs/boot-timeline.md)
- [`docs/security-model.md`](docs/security-model.md)

The `crates/` tree contains the planned Cargo workspace crate manifests. Source files are introduced in numbered implementation parts after the architecture baseline has been reviewed.

## Scope

The initial guest contract is Linux on x86-64 and AArch64. Host backends are KVM on Linux, Windows Hypervisor Platform on Windows, and a constrained Android path described in the platform document. Ordinary Android applications are not assumed to have permission to create arbitrary hardware-accelerated VMs.

## Performance

Cold boot, snapshot restore, and warm restore figures in the documentation are targets and phase budgets only. They are not benchmark results. Performance claims require recorded measurements on the named reference machine and workload.

## License

MIT. See [`LICENSE`](LICENSE).
