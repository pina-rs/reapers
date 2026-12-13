//! Every screen that is not a 3D or camera view, each a port of its
//! Flutter namesake. The routes under `src/routes/` are one line each and
//! call these, so a screen's code reads the same whichever URL shows it.

// A screen is one builder, read top to bottom as the page reads.
#![allow(clippy::too_many_lines)]

pub mod armory;
pub mod codex;
pub mod colophon;
pub mod frame;
pub mod home;
pub mod hunt;
pub mod oath;
pub mod rift;
pub mod rifts;
pub mod roster;
pub mod sanctum;
pub mod simnet;
pub mod soul;
pub mod studio;
pub mod threshold;
pub mod vault;

use std::cell::RefCell;

use crate::routes::Navigation;
use crate::routes::Route;

thread_local! {
	/// The app's router. A press runs outside the reactive owner, where no
	/// context can be read, so the router is kept here for handlers and
	/// tasks to reach.
	static NAVIGATION: RefCell<Option<Navigation>> = const { RefCell::new(None) };
}

/// Makes `navigation` the router every screen moves through.
pub fn install_navigation(navigation: Navigation) {
	NAVIGATION.with_borrow_mut(|installed| *installed = Some(navigation));
}

/// The app's router, once one is installed.
pub fn navigation() -> Option<Navigation> {
	NAVIGATION.with_borrow(Clone::clone)
}

/// Opens `route` over the current screen.
pub fn open(route: impl Into<Route>) {
	if let Some(navigation) = navigation() {
		navigation.navigate(route);
	}
}

/// Goes back to the screen before.
pub fn back() {
	if let Some(navigation) = navigation() {
		navigation.back();
	}
}

/// Goes back to the screen before, or home when there is no history entry
/// beneath this screen (for example after a deep link).
pub fn back_or_home() {
	if let Some(navigation) = navigation()
		&& !navigation.back()
	{
		navigation.replace(Route::Index);
	}
}

/// Goes home: the sanctum, or the threshold for an unbound player.
pub fn home() {
	if let Some(navigation) = navigation() {
		navigation.replace(Route::Index);
	}
}

/// Renders `render` for the open player, or a Second Ink loading/recovery
/// page when books are still opening, unreadable, or not yet oathbound
/// (so deep links never land on a blank `View()`).
pub fn with_player(
	render: impl FnOnce(&reapers_rules::PlayerState) -> leptoskit::prelude::Element,
) -> leptoskit::prelude::Element {
	use leptoskit::reactive::traits::With as _;

	let game = crate::state::Game::get();
	game.books.with(|books| {
		match books {
			crate::state::Books::Open(player) if player.oath_taken() => render(player),
			crate::state::Books::Open(_) => threshold::page(),
			crate::state::Books::Opening => home::opening_books(),
			crate::state::Books::Unreadable(failure) => home::unreadable(game, failure),
		}
	})
}

/// Handles a platform Back action (Android Back gesture or hardware button).
/// Returns `true` when the app consumed it, `false` when the platform should
/// leave the app.
///
/// A sheet laid over the screen is put away first. A hunt, rift or studio
/// then leaves the way its own way back does, so its fight, session and
/// specimen stop with it. Every other screen pops one route. A screen with
/// no route beneath it (a deep link, or one reached by replacing the root)
/// goes home instead of quitting, and Back at the true root is consumed:
/// the Home gesture is how the player leaves Reapers.
pub fn handle_system_back(game: crate::state::Game) -> bool {
	use leptoskit::reactive::traits::GetUntracked as _;
	use leptoskit::reactive::traits::Set as _;

	if !game.arrived.get_untracked() {
		return true;
	}
	if game.overlay.get_untracked().is_some() {
		game.overlay.set(None);
		return true;
	}
	let Some(navigation) = navigation() else {
		return false;
	};
	match navigation.current() {
		Route::Hunt(_) | Route::Practice => {
			hunt::leave(game);
			true
		}
		Route::Rift(_) => {
			rift::leave_current(game);
			true
		}
		Route::Studio => {
			if crate::studio::specimen()
				.get_untracked()
				.is_some_and(|specimen| specimen.book)
			{
				crate::studio::act(|specimen| specimen.book = false);
			} else {
				crate::studio::leave();
			}
			true
		}
		Route::Oath if oath::is_turning() => true,
		// Home is the root of the game: Back does not pop whatever was
		// visited before a screen returned here with `replace`.
		Route::Index => true,
		_ => {
			back_or_home();
			true
		}
	}
}
