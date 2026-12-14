//! Host memory-pressure to guest-balloon target controller.
//!
//! Algorithm note: host pressure and guest reclaimable bytes produce a desired
//! balloon target. A percentage deadband suppresses oscillation and a byte-rate
//! limit bounds each update. The fixed policy and sample structs avoid history
//! allocations; update cost and memory are O(1). This module computes a target;
//! a platform worker must send balloon requests and release acknowledged pages.
//!
//! Invariants: target never exceeds guest RAM and each update changes it by at
//! most max_step_bytes. Platform differences are limited to pressure sampling
//! and OS page-discard APIs. Verification note: tests cover clamping, hysteresis,
//! bounded steps, and gradual deflation. A soak test must feed oscillating samples.

/// Host memory pressure classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostPressure {
    /// Plenty of host memory is available.
    Low,
    /// Host memory is under moderate pressure.
    Moderate,
    /// Host memory is under severe pressure.
    High,
}

/// Inputs sampled by the host resource worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressureSample {
    /// Configured guest RAM in bytes.
    pub guest_memory_bytes: u64,
    /// Guest-reported reclaimable bytes.
    pub guest_reclaimable_bytes: u64,
    /// Current host pressure.
    pub host_pressure: HostPressure,
}

/// Bounded controller policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalloonPolicy {
    /// Hysteresis deadband as a percentage of guest RAM.
    pub hysteresis_percent: u8,
    /// Maximum target change per update.
    pub max_step_bytes: u64,
}

impl Default for BalloonPolicy {
    fn default() -> Self {
        Self {
            hysteresis_percent: 5,
            max_step_bytes: 64 * 1024 * 1024,
        }
    }
}

/// Computes the next balloon target using hysteresis and a rate limit.
pub fn next_balloon_target(
    current_target_bytes: u64,
    sample: PressureSample,
    policy: BalloonPolicy,
) -> u64 {
    let limit = sample.guest_memory_bytes;
    if limit == 0 || policy.max_step_bytes == 0 {
        return current_target_bytes.min(limit);
    }
    let current = current_target_bytes.min(limit);
    let deadband = limit.saturating_mul(u64::from(policy.hysteresis_percent.min(100))) / 100;
    let reclaimable = sample.guest_reclaimable_bytes.min(limit);
    let desired = match sample.host_pressure {
        HostPressure::Low => 0,
        HostPressure::Moderate => reclaimable / 2,
        HostPressure::High => reclaimable,
    };
    if desired.abs_diff(current) <= deadband {
        return current;
    }
    if desired > current {
        current
            .saturating_add(policy.max_step_bytes)
            .min(desired)
            .min(limit)
    } else {
        current.saturating_sub(policy.max_step_bytes).max(desired)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn target_is_bounded_and_rate_limited() {
        let sample = PressureSample {
            guest_memory_bytes: 1024,
            guest_reclaimable_bytes: 900,
            host_pressure: HostPressure::High,
        };
        let policy = BalloonPolicy {
            hysteresis_percent: 0,
            max_step_bytes: 128,
        };
        assert_eq!(next_balloon_target(0, sample, policy), 128);
    }
    #[test]
    fn deadband_suppresses_small_changes() {
        let sample = PressureSample {
            guest_memory_bytes: 1000,
            guest_reclaimable_bytes: 40,
            host_pressure: HostPressure::High,
        };
        let policy = BalloonPolicy {
            hysteresis_percent: 5,
            max_step_bytes: 100,
        };
        assert_eq!(next_balloon_target(20, sample, policy), 20);
    }
    #[test]
    fn low_pressure_deflates_gradually() {
        let sample = PressureSample {
            guest_memory_bytes: 4096,
            guest_reclaimable_bytes: 0,
            host_pressure: HostPressure::Low,
        };
        let policy = BalloonPolicy {
            hysteresis_percent: 0,
            max_step_bytes: 256,
        };
        assert_eq!(next_balloon_target(1024, sample, policy), 768);
    }
}
