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

## Implemented foundation and verification status

The current codebase includes shared guest-address and lifecycle types, an SPSC
ring buffer, checked page-aligned guest RAM, a sparse copy-on-write image
overlay, snapshot-header integrity checks, a lifecycle coordinator, validated
VirtIO descriptor-chain traversal, per-page demand-restore state coordination,
and a bounded balloon-target policy.

These are foundation components, not a complete virtual-machine runtime. The
VirtIO parser currently rejects indirect descriptors rather than dereferencing
untrusted guest tables. The pager module coordinates page states but does not
yet register Linux userfaultfd handlers or Windows placeholder mappings. The
resource module calculates balloon targets but does not yet communicate with a
guest balloon device or discard host pages. Platform hypervisor, GPU, audio,
network, full snapshot-state, guest boot, and production FFI integrations remain
unimplemented and are not advertised as supported.

Rust unit tests are colocated with the implemented foundation modules. The CI formatting workflow applies rustfmt before the test gate is rerun. GitHub
Actions runs formatting, the implemented foundation crate tests, and static
workspace checks. A green result for those jobs does not establish acceptance
of the full fastsys specification or its performance targets.
