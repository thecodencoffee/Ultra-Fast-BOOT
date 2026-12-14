# Platform Constraints and Fallbacks

## Linux hosts

KVM requires a usable /dev/kvm, kernel KVM support, CPU virtualization enabled in firmware, and permission to open the device. The capability probe must distinguish missing device, permission denial, unsupported architecture, unavailable kernel module, and hardware virtualization disabled. Use KVM only when the host and guest architecture combination is supported.

Userfaultfd availability depends on kernel configuration, system policy, process privileges and the specific registration mode. Probe the required missing-page mode at runtime. If it is denied or unavailable, use a private file-backed mapping and report that lazy fault interception is unavailable; do not claim equivalent fault-time service or restore latency.

Huge pages are opportunistic. Use hugetlb pages only when configured and available; otherwise use normal host pages and report the actual page size. DMA-BUF/Vulkan external memory and compositor import depend on GPU driver, kernel and compositor support. If unavailable, use a shared-memory framebuffer path with explicit copy cost and reduced presentation performance.

Wayland and X11 are distinct presentation integrations. The embedder must provide an appropriate surface/window handle and ensure it remains valid until detach completes.

## Android hosts

An ordinary sandboxed Android application must not assume direct access to /dev/kvm; SELinux and device permissions commonly block it. A privileged/system/vendor build may use KVM only when device nodes, policy and kernel support authorize access. This is not a general Play-distributed application capability.

Android Virtualization Framework (AVF) provides a separate managed virtualization route on supported devices and OS releases, subject to platform APIs, image format, permission model and vendor enablement. AVF is not a generic direct KVM ioctl path for arbitrary app code. Integrate it only through documented AVF APIs available to the deployment class; if the required API is unavailable, return HardwareVirtualizationUnavailable with an explanation.

Userfaultfd can be unavailable or restricted by Android kernel configuration and SELinux policy. Fallback to private file-backed memory with prefetching, with no claim of equivalent demand-fault behavior. Hardware-buffer and Vulkan external-memory presentation require compatible platform/driver support and native-window lifetime discipline. Otherwise use shared-memory presentation and report its copy overhead.

## Windows hosts

WHP is an optional Windows feature. Probe WHv capability and partition creation before configuring the VM. When unavailable, return a typed error identifying the optional Hyper-V/Windows Hypervisor Platform feature and instruct the embedder to enable the Windows feature and reboot where required. Do not silently emulate a hypervisor.

Windows does not expose Linux userfaultfd semantics for arbitrary faults in a mapped guest RAM region. Placeholder-based virtual address reservation and file mapping can arrange sparse backing and prefetch, but do not provide the same general per-touch userspace missing-page callback. Any implementation that requires exact on-touch paging must use a verified platform mechanism or refuse that mode; it must not claim equivalence based only on background prefetch.

DXGI shared handles and swap-chain presentation require compatible formats, adapter/device sharing and valid HWND lifetime. If unavailable, expose a shared-memory framebuffer capability.

## Cross-platform limits

KVM and WHP APIs expose different CPU state and exit semantics; snapshots are portable only within explicitly defined CPU-feature and device compatibility sets. Graphics sharing depends on driver capabilities and is not guaranteed by the host OS name alone. Audio/input APIs and thread-affinity APIs vary by platform. Capability probing reports actual negotiated backends, not intended features.

## Fallback policy

Every fallback has a capability identifier and an observable reason. No fallback may be reported as hardware acceleration, zero-copy, userfaultfd paging, or full VM isolation unless that property is genuinely provided. A backend that cannot safely support a required guest contract fails initialization with a structured error.
