//! The interface: Second Ink's hand ([`ink`]), its type ([`text`]), and the
//! kit every screen is made of ([`kit`]), in paper on the vigil page, lit by
//! the bound reaper's own light.

pub mod ink;
pub mod kit;
mod text;

pub use text::alert_body;
pub use text::aside;
pub use text::body;
pub use text::display;
pub use text::display_words;
pub use text::figure;
pub use text::fitted_display;
pub use text::fitted_title;
pub use text::heading;
pub use text::label;
pub use text::margin;
pub use text::prose;
pub use text::section_label;
pub use text::status_body;
pub use text::wound_words;

use crate::state::Game;
use crate::theme::Rgb;
use crate::theme::UNBOUND;

/// The light the interface is lit with: the bound reaper's class's spot
/// (§3.2), or paper before any reaper is bound.
pub fn light() -> Rgb {
	use leptoskit::reactive::traits::With as _;

	leptoskit::reactive::owner::use_context::<Game>().map_or(UNBOUND, |game| {
		game.books.with(|books| {
			match books {
				crate::state::Books::Open(player) if player.oath_taken() => {
					crate::theme::light(player.genome().reaper_class)
				}
				_ => UNBOUND,
			}
		})
	})
}

thread_local! {
	/// An owner that lives as long as the app, for state a screen keeps
	/// between renders. A signal made during a render belongs to that render
	/// and is gone by the next one.
	static LASTING: std::cell::RefCell<Option<leptoskit::reactive::owner::Owner>> =
		const { std::cell::RefCell::new(None) };
}

/// Makes the current owner's child the home of [`lasting`] state. The app
/// calls it once, where it starts.
pub fn install_lasting_owner() {
	if let Some(owner) = leptoskit::reactive::owner::Owner::current() {
		LASTING.with_borrow_mut(|lasting| *lasting = Some(owner.child()));
	}
}

/// Runs `make` under the app's lasting owner, so the signals it creates
/// outlive the render that first asked for them.
pub fn lasting<T>(make: impl FnOnce() -> T) -> T {
	match LASTING.with_borrow(Clone::clone) {
		Some(owner) => owner.with(make),
		None => make(),
	}
}
