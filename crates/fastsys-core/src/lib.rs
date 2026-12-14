//! Serialized VM lifecycle state machine.
//!
//! Only the coordinator thread owns and mutates this value. Worker threads
//! send events and acknowledge barriers; they do not mutate lifecycle state.
use fastsys_types::{FastsysError, VmState};

/// Event that may advance the VM lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleEvent {
    /// Configuration was validated.
    ConfigurationValidated,
    /// Embedder requested cold start.
    StartRequested,
    /// Guest entered execution after boot.
    GuestEntered,
    /// All vCPU workers reached a pause barrier.
    PauseBarrierReached,
    /// Embedder requested resume.
    ResumeRequested,
    /// VM and devices are quiesced for snapshotting.
    SnapshotRequested,
    /// Snapshot committed durably.
    SnapshotCommitted,
    /// Snapshot capture aborted without losing paused state.
    SnapshotAborted,
    /// Snapshot compatibility checks and state installation completed.
    RestoreValidated,
    /// Shutdown requested.
    ShutdownRequested,
    /// All workers/resources were released.
    TeardownCompleted,
}

/// Lifecycle coordinator for one VM.
#[derive(Debug)]
pub struct LifecycleCoordinator {\n    state: VmState,\n    transition_count: u64,\n}

impl LifecycleCoordinator {
    /// Creates a coordinator for a newly created VM.
    pub const fn new() -> Self {\n        Self {\n            state: VmState::Created,\n            transition_count: 0,\n        }\n    }
    /// Creates a coordinator whose snapshot is awaiting validation.
    pub const fn restoring() -> Self {\n        Self {\n            state: VmState::Restoring,\n            transition_count: 0,\n        }\n    }
    /// Returns current state.
    pub const fn state(&self) -> VmState {\n        self.state\n    }
    /// Returns successful transition count.
    pub const fn transition_count(&self) -> u64 {\n        self.transition_count\n    }

    /// Applies a legal event or returns a typed error without mutating state.
    pub fn apply(&mut self, event: LifecycleEvent) -> Result<VmState, FastsysError> {
        use LifecycleEvent as E;
        use VmState as S;
        let next = match (self.state, event) {
            (S::Created, E::ConfigurationValidated) => S::Configured,
            (S::Configured, E::StartRequested) => S::Booting,
            (S::Booting, E::GuestEntered) => S::Running,
            (S::Running, E::PauseBarrierReached) => S::Paused,
            (S::Paused, E::ResumeRequested) => S::Running,
            (S::Paused, E::SnapshotRequested) => S::Snapshotting,
            (S::Snapshotting, E::SnapshotCommitted | E::SnapshotAborted) => S::Paused,
            (S::Restoring, E::RestoreValidated) => S::Paused,
            (S::Stopping, E::TeardownCompleted) => S::Stopped,
            (S::Stopped, _) => return Err(FastsysError::AlreadyStopped),
            (_, E::ShutdownRequested) => S::Stopping,
            (S::Running, E::SnapshotRequested) => return Err(FastsysError::QuiesceRequired),
            _ => return Err(FastsysError::InvalidState),
        };
        self.state = next;
        self.transition_count = self.transition_count.saturating_add(1);
        Ok(next)
    }
}
impl Default for LifecycleCoordinator {\n    fn default() -> Self {\n        Self::new()\n    }\n}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cold_boot_pause_snapshot_resume_shutdown() {
        let mut vm = LifecycleCoordinator::new();
        assert_eq!(
            vm.apply(LifecycleEvent::ConfigurationValidated),
            Ok(VmState::Configured)
        );
        assert_eq!(
            vm.apply(LifecycleEvent::StartRequested),
            Ok(VmState::Booting)
        );
        assert_eq!(vm.apply(LifecycleEvent::GuestEntered), Ok(VmState::Running));
        assert_eq!(
            vm.apply(LifecycleEvent::PauseBarrierReached),
            Ok(VmState::Paused)
        );
        assert_eq!(
            vm.apply(LifecycleEvent::SnapshotRequested),
            Ok(VmState::Snapshotting)
        );
        assert_eq!(
            vm.apply(LifecycleEvent::SnapshotCommitted),
            Ok(VmState::Paused)
        );
        assert_eq!(
            vm.apply(LifecycleEvent::ResumeRequested),
            Ok(VmState::Running)
        );
        assert_eq!(
            vm.apply(LifecycleEvent::ShutdownRequested),
            Ok(VmState::Stopping)
        );
        assert_eq!(
            vm.apply(LifecycleEvent::TeardownCompleted),
            Ok(VmState::Stopped)
        );
    }

    #[test]
    fn refuses_snapshot_without_quiesce_barrier() {
        let mut vm = LifecycleCoordinator::new();
        vm.apply(LifecycleEvent::ConfigurationValidated).unwrap();
        vm.apply(LifecycleEvent::StartRequested).unwrap();
        vm.apply(LifecycleEvent::GuestEntered).unwrap();
        assert_eq!(
            vm.apply(LifecycleEvent::SnapshotRequested),
            Err(FastsysError::QuiesceRequired)
        );
        assert_eq!(vm.state(), VmState::Running);
    }

    #[test]
    fn restore_requires_validation_before_resume() {
        let mut vm = LifecycleCoordinator::restoring();
        assert_eq!(
            vm.apply(LifecycleEvent::ResumeRequested),
            Err(FastsysError::InvalidState)
        );
        assert_eq!(
            vm.apply(LifecycleEvent::RestoreValidated),
            Ok(VmState::Paused)
        );
        assert_eq!(
            vm.apply(LifecycleEvent::ResumeRequested),
            Ok(VmState::Running)
        );
    }

    #[test]
    fn illegal_transition_does_not_mutate_state() {
        let mut vm = LifecycleCoordinator::new();
        assert_eq!(\n            vm.apply(LifecycleEvent::ResumeRequested),\n            Err(FastsysError::InvalidState)\n        );
        assert_eq!(vm.state(), VmState::Created);
    }
}
