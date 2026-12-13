//! Home. Which screen it is depends on one thing: whether the player has
//! been bound to a reaper yet.

use leptoskit::prelude::*;

use super::sanctum;
use super::threshold;
use crate::l10n::Messages as _;
use crate::state::Books;
use crate::state::BooksFailure;
use crate::state::Game;
use crate::theme::UNBOUND;
use crate::theme::space;
use crate::ui::kit::ErrorPage;
use crate::ui::kit::LoadingNotice;

/// Leave the ledger its full measure and at least 400 pt for the subject.
/// Keep the same children on resize so a live stage never loses its canvas.
pub(super) fn spread(subject: Element, ledger: Element) -> Element {
	let layout = if wide() {
		format!(
			"max-w-[{}px] flex-row items-center",
			2 * space::COLUMN_OUTER
		)
	} else {
		String::new()
	};
	View()
		.class(format!("w-full self-center {layout}"))
		.child(subject)
		.child(ledger)
}

pub(super) fn wide() -> bool {
	crate::platform::viewport().0 >= f64::from(space::COLUMN_OUTER + 400)
}

/// The home screen for the books as they stand.
pub fn page() -> Element {
	let game = Game::get();
	game.books.with(|books| {
		match books {
			Books::Opening => opening_books(),
			Books::Unreadable(failure) => unreadable(game, failure),
			// A debug build may open at a bench instead: the gallery, which
			// steps the studio through every reaper and outfit
			// (REAPERS_GALLERY), the depth bench, which shows what the
			// platform's AR measures of the room (REAPERS_DEPTH_PROBE), or the
			// arms bench, which plays every weapon's motions and the orb
			// (REAPERS_ARMS_BENCH).
			#[cfg(any(debug_assertions, test))]
			Books::Open(player) if game.flags.gallery => crate::studio::gallery(player.genome()),
			#[cfg(any(debug_assertions, test))]
			Books::Open(_) if game.flags.depth_probe => crate::dev::probe::page(),
			#[cfg(any(debug_assertions, test))]
			Books::Open(_) if game.flags.arms_bench => crate::dev::arms::page(),
			Books::Open(player) if player.oath_taken() => sanctum::page(player),
			Books::Open(_) => threshold::page(),
		}
	})
}

pub(crate) fn opening_books() -> Element {
	let words = crate::app::messages();
	LoadingNotice::new(words.startup_opening_books(), UNBOUND)
		.view()
		.test_id("opening-books")
}

/// Shown when the player could not be read at all: a damaged save, or a
/// keeper that cannot be reached.
pub(crate) fn unreadable(game: Game, failure: &BooksFailure) -> Element {
	let words = crate::app::messages();
	let text = match failure {
		BooksFailure::Unreachable => words.common_unreachable(),
		BooksFailure::Damaged | BooksFailure::Misbuilt(_) => words.startup_unreadable(),
	};
	if let BooksFailure::Misbuilt(error) = failure {
		// A build whose flags cannot work says why, for whoever built it.
		crate::platform::log(&error.to_string());
	}
	ErrorPage::new(
		words.common_failed_title(),
		text,
		words.common_retry(),
		UNBOUND,
	)
	.on_action(move || game.retry())
}
