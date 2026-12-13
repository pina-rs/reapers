//! The top of the page: a husk drawn out.
//!
//! As the page opens, a sigil's lights catch one after another and its
//! thread runs between them, and then the husk gathers itself into view in
//! the crosshair, as a hunt opens in the game. The words beside it say what
//! the game is. Under reduced motion it is all already there; scrolled
//! away, the husk bolts.

use std::time::Duration;

use leptoskit::prelude::*;

use super::art;
use super::ui::BONE;
use super::ui::SOUL;
use super::ui::Weight;
use super::ui::ash_label;
use super::ui::link;
use super::ui::paragraph;
use super::ui::section;
use super::ui::text_class;
use super::ui::token;
use crate::config::app_url;
use crate::l10n::En;
use crate::l10n::Messages as _;

/// The husk the page opens on.
const HUSK: &str = "asset://nfts/degenApes_1.webp";

/// How long a sigil's light waits after the one before it.
const CATCH: u64 = 110;
/// When the first light catches.
const FIRST: u64 = 0;
/// When the last light has caught and the sights lock in.
const DRAWN_OUT: u64 = FIRST + CATCH * (art::SIGIL.len() as u64);

/// Static position classes for each light of [`art::SIGIL`] inside the 100 by
/// 75 art box (`left = x%`, `top = (y / 75.0 * 100.0)%`). Verified by unit test
/// against [`art::SIGIL`].
const LIGHT_CLASSES: [&str; art::SIGIL.len()] = [
	concat!(
		"absolute left-[10%] top-[40%] w-6 h-6 -translate-x-1/2 -translate-y-1/2 \
		 items-center justify-center rounded-full bg-[",
		token!(SOUL),
		"26]"
	),
	concat!(
		"absolute left-[29%] top-[16%] w-6 h-6 -translate-x-1/2 -translate-y-1/2 \
		 items-center justify-center rounded-full bg-[",
		token!(SOUL),
		"26]"
	),
	concat!(
		"absolute left-[50%] top-[29.333332%] w-6 h-6 -translate-x-1/2 -translate-y-1/2 \
		 items-center justify-center rounded-full bg-[",
		token!(SOUL),
		"26]"
	),
	concat!(
		"absolute left-[71%] top-[10.666667%] w-6 h-6 -translate-x-1/2 -translate-y-1/2 \
		 items-center justify-center rounded-full bg-[",
		token!(SOUL),
		"26]"
	),
	concat!(
		"absolute left-[90%] top-[34.666668%] w-6 h-6 -translate-x-1/2 -translate-y-1/2 \
		 items-center justify-center rounded-full bg-[",
		token!(SOUL),
		"26]"
	),
];

const LIGHT_CORE_CLASS: &str = concat!("w-2 h-2 rounded-full bg-[", token!(SOUL), "]");

fn at(milliseconds: u64) -> Duration {
	Duration::from_millis(milliseconds)
}

/// One light of the sigil, catching at its turn.
fn light(index: usize, class: &str) -> Element {
	let catch = Motion::enter(Pose::new().scale(0.2).opacity(0.0))
		.spring(Spring::BOUNCY)
		.delay(at(FIRST + CATCH * index as u64));
	View()
		.class(class)
		.motion(catch)
		.child(View().class(LIGHT_CORE_CLASS))
}

/// The husk, its plate, and the sigil that drew it out.
fn drawing_out() -> Element {
	let thread = art::thread(&art::SIGIL, SOUL)
		.class("absolute inset-0 w-full h-full")
		.motion(
			Motion::enter(Pose::new().clip(Inset::from_left(0.0)))
				.duration(at(CATCH * (art::SIGIL.len() as u64 - 1)))
				.delay(at(FIRST))
				.easing(Easing::Linear),
		);
	// Paint the hero husk immediately at full opacity so LCP is never delayed
	// behind an entrance timer, settling gently in place as the sigil draws.
	let gather = Motion::enter(Pose::new().scale(0.96)).duration(at(320));
	let plate = View()
		.class(concat!(
			"absolute left-[33%] top-[36%] w-[34%] aspect-square -rotate-3 border border-[",
			token!(BONE),
			"33]"
		))
		.motion(gather)
		.child(Image(HUSK).class("w-full h-full").aria_hidden(true));
	// Scrolled away, the husk bolts.
	let bolts = Motion::keyframes([
		(0.0, Pose::REST),
		(1.0, Pose::new().y(-48.0).rotate(-9.0).opacity(0.0)),
	])
	.easing(Easing::In)
	.in_view(ViewRange::exit());
	let sights = Motion::enter(Pose::new().scale(1.3).opacity(0.0))
		.spring(Spring::SNAPPY)
		.delay(at(DRAWN_OUT));
	let crosshair = View()
		.class("absolute left-[27%] top-[28%] w-[46%] aspect-square")
		.motion(sights)
		.child(art::crosshair(BONE).class("w-full h-full"));
	let mut art_box = View()
		.id("hero-art")
		.aria_hidden(true)
		.class("relative w-full md:w-[46%] aspect-[4/3] shrink-0")
		.child(View().class("absolute inset-0").motion(bolts).child(plate))
		.child(thread);
	for (index, class) in LIGHT_CLASSES.into_iter().enumerate() {
		art_box = art_box.child(light(index, class));
	}
	art_box.child(crosshair)
}

/// The top of the page.
pub fn hero() -> Element {
	let words = &En;
	let rise = |step: u64| {
		Motion::enter(Pose::new().y(12.0).opacity(0.0))
			.duration(at(320))
			.delay(at(60 * step))
	};
	let actions = View()
		.class("flex-row flex-wrap gap-x-4 gap-y-2 items-center")
		.motion(rise(2))
		.child(link(words.hero_play(), app_url(), Weight::Primary))
		.child(link(words.hero_how(), "#hunt", Weight::Quiet));
	let text = View()
		.class("w-full gap-6 md:flex-1")
		.child(ash_label(words.hero_kicker()))
		.child(Heading(1, words.hero_title()).class(concat!(
			"text-[52px] md:text-[88px] font-normal text-[",
			token!(BONE),
			"]"
		)))
		.child(paragraph(words.hero_lead(), text_class!(19, BONE)).motion(rise(1)))
		.child(actions)
		.child(paragraph(words.hero_status(), text_class!(14, ASH)).motion(rise(3)));
	section("top", words.hero_title()).child(
		View()
			.class(concat!(
				token!(COLUMN),
				" pt-4 pb-10 md:pt-16 md:pb-20 gap-8 md:gap-16 md:flex-row-reverse md:items-center"
			))
			.child(drawing_out())
			.child(text),
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sigil_light_positions_match_the_sigil_box() {
		for ((x, y), class) in art::SIGIL.into_iter().zip(LIGHT_CLASSES) {
			let (left, top) = (x, y / 75.0 * 100.0);
			assert_eq!(
				class,
				format!(
					"absolute left-[{left}%] top-[{top}%] w-6 h-6 -translate-x-1/2 \
					 -translate-y-1/2 items-center justify-center rounded-full bg-[{SOUL}26]"
				)
			);
		}
	}
}
