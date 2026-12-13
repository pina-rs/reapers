//! Who made what the game is made of, and the sound switches that go with
//! it — printed on the dark vigil page with genuine Second Ink switches.
//!
//! The recordings are free to use on the condition that their composer is
//! named in his own words, so this page is part of what lets the game use
//! them. Its credit lines are `assets/music/CREDITS.md`'s, word for word;
//! the test below holds the two together.

use leptoskit::prelude::*;

use crate::l10n::Messages as _;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::fit_display_line;
use crate::theme::seed_for;
use crate::theme::space;
use crate::ui::body;
use crate::ui::heading;
use crate::ui::kit::BackButton;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::Toggle;
use crate::ui::kit::ToggleKind;
use crate::ui::kit::divider;
use crate::ui::kit::measure;
use crate::ui::label;
use crate::ui::light;

/// The colophon.
pub fn page() -> Element {
	let game = Game::get();
	let words = crate::app::messages();
	let spot = light();
	let music = game.music.get();
	let effects = game.effects.get();
	let title = words.colophon_title();

	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.test_id("colophon")
		.child(
			ScrollView().class("flex-1 w-full").child(
				View()
					.class(format!(
						"w-full max-w-[{}px] self-center px-[{}px] pt-safe-offset-2 pb-safe-offset-8 gap-3",
						space::COLUMN_OUTER,
						space::MARGIN
					))
					.child(BackButton::new().back_or_home())
					.child(label(words.colophon_overline(), Step::S2.size(), ASH))
					.child(heading(
						1,
						title,
						fit_display_line(title, measure(), Step::S6),
						PAPER,
					))
					.child(
						View()
							.class("w-full gap-1 pt-2")
							.child(
								Toggle::new(
									ToggleKind::Switch,
									words.colophon_music(),
									music,
									spot,
								)
								.test_id("colophon-music")
								.on_press(move || game.toggle_music()),
							)
							.child(
								Toggle::new(
									ToggleKind::Switch,
									words.colophon_effects(),
									effects,
									spot,
								)
								.test_id("colophon-effects")
								.on_press(move || game.toggle_effects()),
							),
					)
					.child(
						View()
							.class("w-full pt-4")
							.child(SectionHeading::new(words.colophon_effects_heading()).view()),
					)
					.child(credit(
						words.colophon_effects_place(),
						words.colophon_effects_piece(),
						words.colophon_effects_credit(),
					))
					.child(
						View()
							.class("w-full pt-4")
							.child(SectionHeading::new(words.colophon_music_heading()).view()),
					)
					.child(credit(
						words.colophon_sanctum(),
						words.colophon_sanctum_piece(),
						words.colophon_sanctum_credit(),
					))
					.child(credit(
						words.colophon_hunt(),
						words.colophon_hunt_piece(),
						words.colophon_hunt_credit(),
					))
					.child(credit(
						words.colophon_rift(),
						words.colophon_rift_piece(),
						words.colophon_rift_credit(),
					))
					.child(
						View()
							.class("w-full pt-4")
							.child(SectionHeading::new(words.colophon_sight_heading()).view()),
					)
					.child(credit(
						words.colophon_sight(),
						words.colophon_depth_piece(),
						words.colophon_depth_credit(),
					))
					.child(
						View()
							.class("w-full pt-4")
							.child(SectionHeading::new(words.colophon_type_heading()).view()),
					)
					.child(credit(
						words.colophon_type(),
						words.colophon_type_piece(),
						words.colophon_type_credit(),
					)),
			),
		)
}

/// One thing somebody else made: where it is used, what it is, and whose
/// it is. All labels sit at `Step::S1` (11pt) or above.
fn credit(place: &str, what: &str, whose: &str) -> Element {
	View()
		.class("w-full gap-1 pt-1")
		.child(label(place, Step::S2.size(), ASH))
		.child(body(what, Step::S4.size(), PAPER))
		.child(crate::ui::aside(whose))
		.child(View().class("pt-2").child(divider(seed_for(place))))
}

#[cfg(test)]
mod tests {
	use crate::l10n::En;
	use crate::l10n::Messages;

	const CREDITS: &str = include_str!("../../../../assets/music/CREDITS.md");

	#[test]
	fn the_credit_lines_are_the_composers_own_words() {
		for line in [
			En.colophon_sanctum_credit(),
			En.colophon_hunt_credit(),
			En.colophon_rift_credit(),
		] {
			assert!(CREDITS.contains(&format!("- {line}")), "{line}");
		}
	}
}
