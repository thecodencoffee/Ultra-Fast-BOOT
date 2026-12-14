//! Per-page demand-restore state coordination.
//!
//! Algorithm note: pages transition Missing -> Loading -> Present. A loader
//! claims Missing before I/O; concurrent claimants observe Loading and join the
//! existing completion path. A BTreeMap is chosen over a dense array because
//! snapshot page identifiers may be sparse. Lookup is O(log n), metadata O(n).
//! This synchronous state coordinator does not claim to implement OS fault
//! delivery; a pager worker must serialize state changes through a command queue.
//!
//! Invariants: only Missing can be claimed; only Loading can complete or fail;
//! Present cannot be overwritten by a late prefetch. Verification note: tests
//! cover duplicate claims, legal transitions, retry after failure, and invalid
//! completion. Worker-level stress tests remain required for concurrent faults.

use fastsys_types::FastsysError;
use std::collections::BTreeMap;

/// State of one snapshot-backed guest page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageState {
    /// Page has not been loaded.
    Missing,
    /// One loader owns the page read.
    Loading,
    /// Page contents are available to the guest.
    Present,
}

/// Coordinates load ownership for guest page numbers.
#[derive(Debug, Default)]
pub struct PageStateMap {
    pages: BTreeMap<u64, PageState>,
}

impl PageStateMap {
    /// Creates an empty page-state map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a page as missing; duplicate registration is rejected.
    pub fn register_missing(&mut self, page: u64) -> Result<(), FastsysError> {
        if self.pages.contains_key(&page) {
            return Err(FastsysError::InvalidArgument("page is already registered"));
        }
        self.pages.insert(page, PageState::Missing);
        Ok(())
    }

    /// Claims a missing page; false means another loader owns or finished it.
    pub fn begin_load(&mut self, page: u64) -> Result<bool, FastsysError> {
        let state = self
            .pages
            .get_mut(&page)
            .ok_or(FastsysError::AddressUnmapped)?;
        match state {
            PageState::Missing => {
                *state = PageState::Loading;
                Ok(true)
            }
            PageState::Loading | PageState::Present => Ok(false),
        }
    }

    /// Marks a claimed page present after installing its contents.
    pub fn complete_load(&mut self, page: u64) -> Result<(), FastsysError> {
        let state = self
            .pages
            .get_mut(&page)
            .ok_or(FastsysError::AddressUnmapped)?;
        if *state != PageState::Loading {
            return Err(FastsysError::InvalidState);
        }
        *state = PageState::Present;
        Ok(())
    }

    /// Returns a failed load to Missing so a later fault can retry.
    pub fn fail_load(&mut self, page: u64) -> Result<(), FastsysError> {
        let state = self
            .pages
            .get_mut(&page)
            .ok_or(FastsysError::AddressUnmapped)?;
        if *state != PageState::Loading {
            return Err(FastsysError::InvalidState);
        }
        *state = PageState::Missing;
        Ok(())
    }

    /// Returns the current state of a registered page.
    pub fn state(&self, page: u64) -> Option<PageState> {
        self.pages.get(&page).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn load_claim_is_unique_and_completion_is_terminal() {
        let mut pages = PageStateMap::new();
        pages.register_missing(7).unwrap();
        assert_eq!(pages.begin_load(7), Ok(true));
        assert_eq!(pages.begin_load(7), Ok(false));
        pages.complete_load(7).unwrap();
        assert_eq!(pages.state(7), Some(PageState::Present));
        assert_eq!(pages.begin_load(7), Ok(false));
    }
    #[test]
    fn failed_load_can_be_retried() {
        let mut pages = PageStateMap::new();
        pages.register_missing(9).unwrap();
        assert_eq!(pages.begin_load(9), Ok(true));
        pages.fail_load(9).unwrap();
        assert_eq!(pages.state(9), Some(PageState::Missing));
        assert_eq!(pages.begin_load(9), Ok(true));
    }
    #[test]
    fn rejects_completion_without_claim() {
        let mut pages = PageStateMap::new();
        pages.register_missing(11).unwrap();
        assert_eq!(pages.complete_load(11), Err(FastsysError::InvalidState));
    }
}
