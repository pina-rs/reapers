//! The capture, as the page scrolls: the orb pulses once, twice, three
//! times, and seals.
//!
//! The section is a stage. Where the browser can drive animations from the
//! scroll, `assets/app.css` makes it three screens tall and pins its middle,
//! so the reader's own scrolling counts the pulses: each one swells the orb,
//! sends a ring out across the floor and lights its word. Anywhere else, and
//! for anyone who asks for less motion, it is one screen with the orb, its
//! rings and the words all at rest: "One. Two. Three. Sealed."

use leptoskit::native::Role;
use leptoskit::prelude::*;

use super::art;
use super::ui::SOUL;
use super::ui::ash_label;
use super::ui::paragraph;
use super::ui::section;
use super::ui::text_class;
use super::ui::token;
use crate::l10n::En;
use crate::l10n::Messages as _;

/// The stage's scroll, which everything in it follows.
const TIMELINE: &str = "capture";

/// Where in the stage's scroll each pulse lands.
const PULSES: [f32; 3] = [0.3, 0.5, 0.7];
/// Where the orb seals.
const SEALED: f32 = 0.86;

const RIPPLE_CLASSES: [&str; 3] = [
	concat!(
		"absolute left-1/2 top-1/2 w-[118%] h-[118%] -translate-x-1/2 -translate-y-1/2 \
		 rounded-full border border-[",
		token!(SOUL),
		"66]"
	),
	concat!(
		"absolute left-1/2 top-1/2 w-[144%] h-[144%] -translate-x-1/2 -translate-y-1/2 \
		 rounded-full border border-[",
		token!(SOUL),
		"66]"
	),
	concat!(
		"absolute left-1/2 top-1/2 w-[170%] h-[170%] -translate-x-1/2 -translate-y-1/2 \
		 rounded-full border border-[",
		token!(SOUL),
		"66]"
	),
];

const BONE_WORD_CLASS: &str = concat!("text-[40px] md:text-[76px] text-[", token!(BONE), "]");
const SOUL_WORD_CLASS: &str = concat!("text-[40px] md:text-[76px] text-[", token!(SOUL), "]");

/// `poses` played as the stage scrolls past.
fn scrolled(poses: impl IntoIterator<Item = (f32, Pose)>) -> Motion {
	Motion::keyframes(poses)
		.easing(Easing::Linear)
		.follow(TIMELINE, ViewRange::contain())
}

/// The orb: it gathers, swells at each pulse, and settles as it seals.
fn orb() -> Element {
	let swell = Pose::new().scale(1.2);
	let settled = Pose::new().scale(0.86);
	let [p0, p1, p2] = PULSES;
	let poses = [
		(0.0, Pose::new().scale(0.82).opacity(0.45)),
		(0.08, Pose::REST),
		(p0 - 0.02, Pose::REST),
		(p0 + 0.01, swell),
		(p0 + 0.06, Pose::REST),
		(p1 - 0.02, Pose::REST),
		(p1 + 0.01, swell),
		(p1 + 0.06, Pose::REST),
		(p2 - 0.02, Pose::REST),
		(p2 + 0.01, swell),
		(p2 + 0.06, Pose::REST),
		(SEALED - 0.03, Pose::REST),
		(SEALED, settled),
		(1.0, settled),
	];
	View()
		.id("capture-orb")
		.aria_hidden(true)
		.class("absolute inset-0 items-center justify-center")
		.motion(scrolled(poses))
		.child(art::orb(SOUL).class("w-full h-full"))
}

/// The ring a pulse sends out: at rest, one of three ripples round the orb.
fn ripple(class: &str, pulse: f32) -> Element {
	let quiet = Pose::new().scale(0.62).opacity(0.0);
	View().aria_hidden(true).class(class).motion(scrolled([
		(0.0, quiet),
		(pulse, quiet),
		(pulse + 0.01, Pose::new().scale(0.62).opacity(1.0)),
		(pulse + 0.14, Pose::new().scale(1.5).opacity(0.0)),
		(1.0, Pose::new().scale(1.5).opacity(0.0)),
	]))
}

/// A word of the count, ghosted until its pulse lands.
fn word(text: &str, at: f32, class: &str) -> Element {
	let ghost = Pose::new().opacity(0.14);
	Text(text).class(class).motion(scrolled([
		(0.0, ghost),
		(at - 0.02, ghost),
		(at + 0.02, Pose::REST),
		(1.0, Pose::REST),
	]))
}

/// The capture.
pub fn capture() -> Element {
	let words = &En;
	let count = View()
		.id("capture-words")
		.role(Role::Paragraph)
		.class("flex-row flex-wrap justify-center gap-x-4 md:gap-x-8")
		.child(word(words.orb_one(), PULSES[0], BONE_WORD_CLASS))
		.child(word(words.orb_two(), PULSES[1], BONE_WORD_CLASS))
		.child(word(words.orb_three(), PULSES[2], BONE_WORD_CLASS))
		.child(word(words.orb_sealed(), SEALED, SOUL_WORD_CLASS));
	let mut stage = View()
		.class("relative w-[176px] h-[176px] md:w-[260px] md:h-[260px]")
		.child(orb());
	for (class, pulse) in RIPPLE_CLASSES.into_iter().zip(PULSES) {
		stage = stage.child(ripple(class, pulse));
	}
	let note =
		paragraph(words.orb_fail_note(), text_class!(16, ASH, "text-center")).motion(scrolled([
			(0.0, Pose::new().opacity(0.0)),
			(SEALED + 0.03, Pose::new().opacity(0.0)),
			(SEALED + 0.08, Pose::REST),
			(1.0, Pose::REST),
		]));
	section("capture", words.orb_label())
		.timeline(TIMELINE)
		.child(
			View()
				.id("capture-pin")
				.class(concat!(
					token!(COLUMN),
					" min-h-screen py-12 md:py-24 items-center justify-center gap-8 md:gap-14"
				))
				.child(ash_label(words.orb_label()))
				.child(stage)
				.child(
					View()
						.class("items-center gap-4 md:gap-6")
						.child(count)
						.child(note),
				),
		)
}
