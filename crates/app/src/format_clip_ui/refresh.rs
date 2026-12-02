//! Cheap metadata polling, with periodic content checks for filesystems with coarse timestamps.

use super::storage;
use sheaf_core::format_clip::FormatClip;
use std::path::Path;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(250);
const VERIFY: Duration = Duration::from_secs(2);

pub(super) struct Refresh {
    stamp: Option<storage::Stamp>,
    fingerprint: Option<u64>,
    checked: Option<Instant>,
    read: Option<Instant>,
}

impl Refresh {
    pub const fn new() -> Self {
        Self { stamp: None, fingerprint: None, checked: None, read: None }
    }

    pub fn initialized(&mut self, snapshot: &storage::Snapshot) {
        self.stamp = Some(snapshot.stamp);
        self.fingerprint = Some(snapshot.fingerprint);
        self.read = Some(Instant::now());
    }

    /// Record exactly what our writer saved, rather than rereading a possible later writer.
    pub fn written(&mut self, path: &Path, fingerprint: u64) {
        self.stamp = storage::stamp(path);
        self.fingerprint = Some(fingerprint);
        self.checked = None;
        self.read = Some(Instant::now());
    }

    pub fn poll(&mut self, path: &Path, now: Instant) -> Option<FormatClip> {
        if self.checked.is_some_and(|last| now.saturating_duration_since(last) < POLL) {
            return None;
        }
        self.checked = Some(now);
        let stamp = storage::stamp(path);
        let changed = stamp != self.stamp;
        let verify = self.read.is_none_or(|last| now.saturating_duration_since(last) >= VERIFY);
        if !changed && !verify {
            return None;
        }
        self.read = Some(now);
        // A replacement with identical contents is still a new successful external copy, which
        // should supersede a local copy that could not be persisted.
        let known = if changed { None } else { self.fingerprint };
        let Some(snapshot) = storage::try_load(path, known) else {
            self.stamp = stamp;
            return None;
        };
        self.stamp = Some(snapshot.stamp);
        self.fingerprint = Some(snapshot.fingerprint);
        snapshot.value
    }
}
