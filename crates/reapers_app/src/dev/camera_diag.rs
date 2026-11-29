//! The camera's life on a phone, as a physical run sees it: the few
//! transitions that decide whether a hunt opens its picture, with how long
//! after the first one each came.
//!
//! This is exploratory instrumentation for a debug build, kept beside the
//! benches: a release records nothing, and the overlay that shows the ring is
//! only drawn on a hunt's threshold, while it finds its bearings, and while
//! it scans. It names lifecycle states only. It never records room geometry,
//! a camera picture, a player's words, or any identifier.
//!
//! The clock is the host's wall clock, reported before every guest entry
//! point. Times are milliseconds since this ring's first record, so they
//! order the transitions of one run; a device whose clock is changed mid-run
//! can make them jump, and no rule reads them.

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::VecDeque;

/// How many transitions are kept. Enough for a second hunt's first steps and
/// the tail of the hunt before it.
const KEPT: usize = 16;

/// How many of those the overlay shows.
const SHOWN: usize = KEPT;

thread_local! {
	static EVENTS: RefCell<VecDeque<(i64, String)>> = const { RefCell::new(VecDeque::new()) };
	/// The wall clock at the first record, or `None` before it.
	static START: Cell<Option<i64>> = const { Cell::new(None) };
	/// Bumped for every record, so a hunt redraws when the ring changes.
	static REVISION: Cell<u64> = const { Cell::new(0) };
}

/// Whether this build records and shows transitions: a debug build only.
pub const fn enabled() -> bool {
	cfg!(debug_assertions)
}

/// Records one transition, once.
pub fn record(event: impl Into<String>) {
	if !enabled() {
		return;
	}
	let now = crate::platform::now().millis();
	let started = START.with(|start| {
		start.get().unwrap_or_else(|| {
			start.set(Some(now));
			now
		})
	});
	EVENTS.with_borrow_mut(|events| {
		if events.len() == KEPT {
			events.pop_front();
		}
		events.push_back((now.saturating_sub(started), event.into()));
	});
	REVISION.with(|revision| revision.set(revision.get().wrapping_add(1)));
}

/// The transitions the overlay shows, oldest first, or nothing when none has
/// happened.
pub fn line() -> String {
	if !enabled() {
		return String::new();
	}
	EVENTS.with_borrow(|events| {
		events
			.iter()
			.skip(events.len().saturating_sub(SHOWN))
			.map(|(at, event)| format!("+{at}ms {event}"))
			.collect::<Vec<_>>()
			.join("  ·  ")
	})
}

/// Changes whenever a transition is recorded: part of a hunt's fingerprint, so
/// the overlay follows the ring even when nothing else on screen moved.
pub fn revision() -> u64 {
	REVISION.with(Cell::get)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_ring_keeps_the_newest_transitions() {
		if !enabled() {
			return;
		}
		EVENTS.with_borrow_mut(VecDeque::clear);
		START.with(|start| start.set(None));
		for index in 0..KEPT + 2 {
			record(format!("event {index}"));
		}
		let line = line();
		assert!(!line.contains("event 0"), "{line}");
		assert!(line.contains(&format!("event {}", KEPT + 1)), "{line}");
	}
}
