//! The thumbs' half of a hunt: ORB under the left, ringed by the soul it
//! has; FIRE under the right, with what the weapon in hand has left; and the
//! weapons between them. They stand in one band along the foot of the screen,
//! so nothing covers the weapon in the reaper's hand over it.
//!
//! The phone aims; these only say when. They are read over a camera's
//! picture of any brightness, so every word is on opaque ink or paper, and
//! every state is said in words or shape as well as in colour.

use std::f64::consts::FRAC_PI_2;
use std::f64::consts::TAU;

use leptoskit::prelude::*;
use reapers_rules::Archetype;
use reapers_rules::Arsenal;
use reapers_rules::ArtSkill;
use reapers_rules::BladeRules;
use reapers_rules::CaptureRules;
use reapers_rules::GunRules;
use reapers_rules::HuntSim;
use reapers_rules::OrbBlock;
use reapers_rules::Vec3;
use reapers_rules::WeaponKind;

use super::controller::HuntController;
use super::hud::paper_slip;
use super::overlay::ORB_GOLD;
use super::overlay::Sketch;
use super::overlay::colour;
use super::pose::LivePose;
use crate::l10n::Messages;
use crate::lookups::art_name;
use crate::lookups::weapon_name;
use crate::render::pointer::Gesture;
use crate::theme::ASH;
use crate::theme::BONE;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::Rgb;
use crate::theme::Step;
use crate::theme::WOUND;
use crate::theme::seed_for;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::display_words;
use crate::ui::figure;
use crate::ui::ink::Ink;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;

/// The smallest a thumb button is drawn, across, in points.
pub const BUTTON: f64 = 92.0;

/// The side of the square a thumb button and its dial are drawn in: wide
/// enough for the active-reload band and orb cost notch without clipping.
pub const DIAL: f64 = BUTTON + 28.0;
/// The radius of the dial's ring, just outside the button.
const DIAL_RADIUS: f64 = BUTTON / 2.0 + 7.0;
/// How thick the dial's ring is.
const DIAL_WIDTH: f64 = 5.0;
/// How opaque the ground under every word over the room is: enough that
/// the words hold over the brightest room, or the reaper's bone-white arms.
const GROUND_ALPHA: f64 = 0.9;
/// The ink every word over the room sits on, at `GROUND_ALPHA`.
pub const SCRIM: &str = "bg-[#16121ae6]";
/// The contrast every word over the room holds at the worst, with white
/// behind its ground: WCAG's for body text.
const LEGIBLE: f64 = 4.5;
/// Whether a point, from 0 to 1 across and down the view, falls on ORB.
pub fn orb_area(x: f64, y: f64) -> bool {
	x <= 0.36 && y >= 0.5
}

/// What a finger on a fight's view does: a drag turns the view by
/// `per_unit` radians a pixel, and a press on ORB's side of the screen holds
/// ORB until the finger comes up.
///
/// It is handed what it changes, never the screen: the browser hands a
/// gesture to a screen it has already borrowed, and a gesture that reached
/// for the screen again would borrow it twice and abort the game.
pub fn steer(
	gesture: Gesture,
	look: &mut LivePose,
	per_unit: f64,
	controller: Option<&mut HuntController>,
) {
	match gesture {
		Gesture::Drag { dx, dy } => {
			look.drag(f64::from(dx) * per_unit, -f64::from(dy) * per_unit);
		}
		Gesture::Down { x, y } => {
			if let Some(controller) = controller
				&& orb_area(f64::from(x), f64::from(y))
			{
				controller.hold_orb(true);
			}
		}
		Gesture::Up => {
			if let Some(controller) = controller {
				controller.hold_orb(false);
			}
		}
		Gesture::Tap { .. } => {}
	}
}

/// The name of what is in `slot`.
pub fn slot_name(
	words: &dyn Messages,
	slot: usize,
	weapon: WeaponKind,
	art: Option<ArtSkill>,
) -> String {
	match Arsenal::archetype_of(slot) {
		Some(Archetype::Gun) => words.hunt_slot_pistol().to_owned(),
		Some(Archetype::Blade) => words.hunt_slot_knife().to_owned(),
		Some(Archetype::Heavy) => weapon_name(words, weapon).to_owned(),
		Some(Archetype::Art) => {
			art.map_or_else(
				|| words.hunt_slot_no_art().to_owned(),
				|art| art_name(words, art.art).to_owned(),
			)
		}
		None => String::new(),
	}
}

/// Why an orb cannot be thrown right now, in words.
fn orb_reason(words: &dyn Messages, block: OrbBlock) -> String {
	match block {
		OrbBlock::NotFighting => words.hunt_orb_not_fighting().to_owned(),
		OrbBlock::NotWeakened => words.hunt_orb_not_weakened().to_owned(),
		OrbBlock::LowSoul => words.hunt_orb_low_soul(CaptureRules::COST.round() as i64),
		OrbBlock::InFlight => words.hunt_orb_in_flight().to_owned(),
	}
}

/// What the weapon in hand has left, and whether it is ready.
fn readout(words: &dyn Messages, sim: &HuntSim, aim: Vec3) -> String {
	if sim.draw_ticks_left() > 0 {
		return words.hunt_drawing().to_owned();
	}
	match Arsenal::archetype_of(sim.selected_slot()) {
		Some(Archetype::Gun) if sim.reload_jammed() => words.hunt_jammed().to_owned(),
		Some(Archetype::Gun) if sim.in_active_reload() => words.hunt_reload_now().to_owned(),
		Some(Archetype::Gun) if sim.reloading() => words.hunt_reloading().to_owned(),
		Some(Archetype::Gun) if sim.rounds() == 0 => words.hunt_empty().to_owned(),
		Some(Archetype::Gun) if sim.magazine_boosted() => {
			words.hunt_rounds_boosted(sim.rounds(), GunRules::ROUNDS)
		}
		Some(Archetype::Gun) => words.hunt_rounds(sim.rounds(), GunRules::ROUNDS),
		Some(Archetype::Blade) => words.hunt_dives(sim.dive_charges()),
		Some(Archetype::Heavy) if sim.in_reach(aim) => words.hunt_in_reach().to_owned(),
		Some(Archetype::Heavy) => words.hunt_out_of_reach().to_owned(),
		Some(Archetype::Art) => words.hunt_throws(sim.art_charges()),
		None => String::new(),
	}
}

/// Precomputed sRGB-to-linear luminance lookup table for 8-bit colour channels,
/// eliminating `powf(2.4)` from every HUD frame.
static SRGB_LINEAR: std::sync::LazyLock<[f64; 256]> = std::sync::LazyLock::new(|| {
	std::array::from_fn(|byte| {
		let value = byte as f64 / 255.0;
		if value <= 0.040_45 {
			value / 12.92
		} else {
			((value + 0.055) / 1.055).powf(2.4)
		}
	})
});

/// `colour`, lifted toward bone just far enough that words in it hold
/// `LEGIBLE` on a ground of `under` with white behind: a state keeps its
/// hue and is still read in a bright room.
pub fn legible(colour: Rgb, under: Rgb) -> Rgb {
	thread_local! {
		static CACHE: std::cell::RefCell<std::collections::HashMap<(Rgb, Rgb), Rgb>> =
			std::cell::RefCell::new(std::collections::HashMap::with_capacity(32));
	}
	CACHE.with_borrow_mut(|cache| {
		if let Some(&hit) = cache.get(&(colour, under)) {
			return hit;
		}
		let worst = under.lerp(Rgb(255, 255, 255), 1.0 - GROUND_ALPHA);
		let lifted = (0..=20)
			.map(|step| colour.lerp(BONE, f64::from(step) / 20.0))
			.find(|candidate| contrast(*candidate, worst) >= LEGIBLE)
			.unwrap_or(BONE);
		if cache.len() < 128 {
			cache.insert((colour, under), lifted);
		}
		lifted
	})
}

/// WCAG's contrast ratio between two colours.
fn contrast(a: Rgb, b: Rgb) -> f64 {
	let lut = &*SRGB_LINEAR;
	let luminance = |colour: Rgb| {
		0.2126 * lut[usize::from(colour.0)]
			+ 0.7152 * lut[usize::from(colour.1)]
			+ 0.0722 * lut[usize::from(colour.2)]
	};
	let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
	a.max(b) / a.min(b)
}

/// `count` arcs round a dial with a little air between them, the first
/// `lit` of them in `paint`, and a share of the next one when `part` is
/// more than nothing.
fn segments(sketch: &mut Sketch, count: i64, lit: i64, part: f64, paint: Rgb) {
	let centre = (DIAL / 2.0, DIAL / 2.0);
	let span = TAU / count as f64;
	let air = 0.12;
	for index in 0..count {
		let start = -FRAC_PI_2 + span * index as f64 + air / 2.0;
		let sweep = span - air;
		sketch.arc(
			centre,
			DIAL_RADIUS,
			start,
			sweep,
			colour(PAPER, 0.3),
			DIAL_WIDTH,
		);
		let fill = match index.cmp(&lit) {
			std::cmp::Ordering::Less => 1.0,
			std::cmp::Ordering::Equal => part.clamp(0.0, 1.0),
			std::cmp::Ordering::Greater => 0.0,
		};
		if fill > 0.0 {
			sketch.arc(
				centre,
				DIAL_RADIUS,
				start,
				sweep * fill,
				colour(paint, if index < lit { 1.0 } else { 0.5 }),
				DIAL_WIDTH,
			);
		}
	}
}

/// A dial that fills clockwise from twelve o'clock.
fn sweep(sketch: &mut Sketch, fraction: f64, paint: Rgb) {
	let centre = (DIAL / 2.0, DIAL / 2.0);
	sketch.ring(centre, DIAL_RADIUS, colour(PAPER, 0.3), DIAL_WIDTH);
	sketch.arc(
		centre,
		DIAL_RADIUS,
		-FRAC_PI_2,
		TAU * fraction.clamp(0.0, 1.0),
		colour(paint, 1.0),
		DIAL_WIDTH,
	);
}

/// The ring round FIRE: the rounds left, a reload and its bright band, the
/// knife's dives, the class weapon's reach, or the art's next throw.
fn fire_dial(sim: &HuntSim, spot: Rgb, aim: Vec3) -> Sketch {
	let mut sketch = Sketch::default();
	let centre = (DIAL / 2.0, DIAL / 2.0);
	if sim.draw_ticks_left() > 0 {
		let drawn = 1.0 - sim.draw_ticks_left() as f64 / Arsenal::SWITCH_TICKS as f64;
		sweep(&mut sketch, drawn, ASH);
		return sketch;
	}
	match Arsenal::archetype_of(sim.selected_slot()) {
		Some(Archetype::Gun) if sim.reloading() => {
			// The whole reload once round, and the band where FIRE finishes it.
			let share = |tick: i64| tick as f64 / GunRules::RELOAD_TICKS as f64;
			let band_from = share(GunRules::ACTIVE_FROM_TICK);
			let band_to = share(GunRules::ACTIVE_UNTIL_TICK + 1);
			let jammed = sim.reload_jammed();
			sketch.ring(centre, DIAL_RADIUS, colour(PAPER, 0.3), DIAL_WIDTH);
			sketch.arc(
				centre,
				DIAL_RADIUS,
				-FRAC_PI_2 + TAU * band_from,
				TAU * (band_to - band_from),
				colour(ORB_GOLD, if jammed { 0.3 } else { 1.0 }),
				DIAL_WIDTH + 6.0,
			);
			let progress = sim.reload_progress().clamp(0.0, 1.0);
			let paint = if jammed { WOUND } else { PAPER };
			sketch.arc(
				centre,
				DIAL_RADIUS,
				-FRAC_PI_2,
				TAU * progress,
				colour(paint, 0.9),
				DIAL_WIDTH - 2.0,
			);
			let angle = -FRAC_PI_2 + TAU * progress;
			let head = (
				centre.0 + DIAL_RADIUS * angle.cos(),
				centre.1 + DIAL_RADIUS * angle.sin(),
			);
			sketch.dot(head, 6.0, colour(KEY, 1.0));
			sketch.dot(head, 4.5, colour(paint, 1.0));
		}
		Some(Archetype::Gun) => {
			let paint = if sim.magazine_boosted() {
				ORB_GOLD
			} else {
				PAPER
			};
			segments(&mut sketch, GunRules::ROUNDS, sim.rounds(), 0.0, paint);
		}
		Some(Archetype::Blade) => {
			segments(
				&mut sketch,
				BladeRules::DIVE_CHARGES,
				sim.dive_charges(),
				sim.dive_recharge(),
				spot,
			);
		}
		Some(Archetype::Heavy) => {
			let reach = sim.in_reach(aim);
			sweep(
				&mut sketch,
				if sim.diving() {
					1.0 - sim.dive_progress()
				} else {
					1.0
				},
				if reach { spot } else { ASH },
			);
		}
		Some(Archetype::Art) => {
			let charges = sim.stats().art.map_or(0, |art| art.max_charges());
			if charges > 0 {
				segments(
					&mut sketch,
					charges,
					sim.art_charges(),
					1.0 - sim.art_recharge(),
					PAPER,
				);
			}
		}
		None => {}
	}
	sketch
}

/// The ring round ORB: the soul gathered, with a notch at what an orb
/// costs, all gold once one can be thrown.
fn orb_dial(sim: &HuntSim, ready: bool) -> Sketch {
	let mut sketch = Sketch::default();
	let centre = (DIAL / 2.0, DIAL / 2.0);
	let soul = sim.soul() / CaptureRules::SOUL_MAX;
	sweep(&mut sketch, soul, if ready { ORB_GOLD } else { ASH });
	let cost = -FRAC_PI_2 + TAU * CaptureRules::COST / CaptureRules::SOUL_MAX;
	let (dx, dy) = (cost.cos(), cost.sin());
	sketch.line(
		(
			centre.0 + dx * (DIAL_RADIUS - 6.0),
			centre.1 + dy * (DIAL_RADIUS - 6.0),
		),
		(
			centre.0 + dx * (DIAL_RADIUS + 6.0),
			centre.1 + dy * (DIAL_RADIUS + 6.0),
		),
		colour(PAPER, 0.9),
		2.0,
	);
	sketch
}

/// A thumb button inside its dial, the dial over a key ground of its own so
/// its arcs hold over any room.
fn dialled(dial: Sketch, button: Element) -> Element {
	let mut ground = Sketch::default();
	ground.ring(
		(DIAL / 2.0, DIAL / 2.0),
		DIAL_RADIUS,
		colour(KEY, 0.9),
		DIAL_WIDTH + 5.0,
	);
	let paths = ground.into_paths().into_iter().chain(dial.into_paths());
	let mut drawn = Sketch::default();
	drawn.extend(paths);
	View()
		.class(format!(
			"relative w-[{DIAL}px] h-[{DIAL}px] items-center justify-center"
		))
		.child(drawn.into_view(DIAL, DIAL))
		.child(button)
}

/// A thumb button's disc in `ground`, with a rough ring in `ink`, and, where
/// the button takes `presses` of its own, a hatch in `ink` while it is held.
fn disc(ground: Rgb, ink: Rgb, presses: bool, seed: &str) -> (String, Element) {
	let (side, middle) = (BUTTON as f32, BUTTON as f32 / 2.0);
	let seed = seed_for(seed);
	let radius = middle - 2.0;
	let inside: Vec<(f32, f32)> = (0..12)
		.map(|step| {
			let angle = std::f32::consts::TAU * step as f32 / 12.0;
			(
				middle + (radius - 5.0) * angle.cos(),
				middle + (radius - 5.0) * angle.sin(),
			)
		})
		.collect();
	let plate = Plate::new(side, side)
		.stroke(
			&Recipe::once(Mark::hatch(&inside, 7.0, 60), seed.wrapping_add(1)),
			Ink::Current,
			1.2,
		)
		.stroke(
			&Recipe::twice(Mark::circle(middle, middle, radius), seed),
			ink,
			stroke::PRIMARY,
		)
		.over();
	let class = format!(
		"relative w-[{BUTTON}px] h-[{BUTTON}px] rounded-full items-center justify-center bg-[{}] text-[#00000000] {}",
		ground.hex(),
		if presses {
			format!("active:text-[{}]", ink.hex())
		} else {
			String::new()
		}
	);
	(class, plate)
}

/// Everything the thumbs' controls are drawn from.
pub struct Thumbs<'a> {
	pub sim: &'a HuntSim,
	/// The slot in hand.
	pub slot: usize,
	/// Whether the reaper carries each slot into this fight.
	pub carried: [bool; Arsenal::SLOTS],
	/// The class weapon.
	pub weapon: WeaponKind,
	/// The reaper's spot.
	pub spot: Rgb,
	/// Where the crosshair points.
	pub aim: Vec3,
	/// False for a hunt that plays itself: the controls show and cannot be
	/// pressed.
	pub touchable: bool,
	pub on_fire: fn(),
	pub on_slot: fn(usize),
}

/// The controls over a fight, for a thumb: one band along the foot of the
/// screen, ORB to the left, FIRE to the right and the weapons between them,
/// and nothing above it. The weapon in the reaper's hand rests over the band
/// (see [`super::layout`]).
pub fn controls(words: &dyn Messages, thumbs: &Thumbs) -> Element {
	View()
		.class("absolute inset-0")
		.child(orb(words, thumbs.sim))
		.child(rail(words, thumbs))
		.child(fire(words, thumbs))
}

fn orb(words: &dyn Messages, sim: &HuntSim) -> Element {
	let block = sim.orb_block();
	let soul = sim.soul().floor() as i64;
	let (class, plate) = disc(PAPER, KEY, false, "hunt-orb");
	let button = View()
		.class(class)
		.role(leptoskit::native::Role::Button)
		.test_id("hunt-orb")
		.accessibility_label(words.hunt_orb_semantics(soul))
		.aria_description(block.map_or_else(
			|| words.hunt_orb_ready().to_owned(),
			|block| orb_reason(words, block),
		))
		.child(plate)
		.child(display_words(words.hunt_orb(), Step::S5.size(), KEY))
		.child(figure(soul.to_string(), Step::S2.size(), KEY));
	// ORB is heard by the view's gestures: the whole lower left is its hold.
	View()
		.class("absolute left-3 bottom-4 pb-safe")
		.child(dialled(orb_dial(sim, block.is_none()), button))
}

fn fire(words: &dyn Messages, thumbs: &Thumbs) -> Element {
	let sim = thumbs.sim;
	let text = readout(words, sim, thumbs.aim);
	let ready = sim.cooldown_ticks() == 0 && !sim.reloading() && sim.draw_ticks_left() == 0;
	let held = ready || sim.in_active_reload();
	let (class, plate) = disc(KEY, if held { PAPER } else { ASH }, true, "hunt-fire");
	let mut button = Pressable(words.hunt_fire())
		.class(class)
		.test_id("hunt-fire")
		.accessibility_label(words.hunt_fire_semantics(&slot_name(
			words,
			thumbs.slot,
			thumbs.weapon,
			sim.stats().art,
		)))
		.aria_description(text.clone())
		.child(plate)
		.child(display_words(words.hunt_fire(), Step::S5.size(), PAPER))
		.child(
			View()
				.class("max-w-[80px]")
				.test_id("hunt-readout")
				.child(figure(text, Step::S2.size(), PAPER).class("text-center")),
		);
	if thumbs.touchable {
		button = button.on_press(thumbs.on_fire);
	}
	View()
		.class("absolute right-3 bottom-4 pb-safe")
		.child(dialled(
			fire_dial(sim, thumbs.spot, thumbs.aim),
			button.into_view(),
		))
}

/// The weapons, two to a row between the dials, under the name of the one in
/// hand. Where the dials leave too little room for two they stand in one
/// column.
fn rail(words: &dyn Messages, thumbs: &Thumbs) -> Element {
	let art = thumbs.sim.stats().art;
	let mut slots = View().class(format!(
		"flex-row flex-wrap justify-center gap-[6px] max-w-[{}px]",
		2 * space::TARGET + 6
	));
	for index in (0..Arsenal::SLOTS).filter(|&index| thumbs.carried[index]) {
		slots = slots.child(chip(words, thumbs, index, art));
	}
	let name = slot_name(words, thumbs.slot, thumbs.weapon, art);
	let side = DIAL as u32 + space::S3;
	View()
		.class(format!(
			"absolute left-[{side}px] right-[{side}px] bottom-4 pb-safe items-center gap-1"
		))
		.test_id("hunt-rail")
		.child(
			paper_slip("hunt-weapon")
				.class("px-[6px] py-[1px] max-w-full")
				.test_id("hunt-weapon")
				.aria_hidden(true)
				.child(figure(name, Step::S2.size(), KEY).class("text-center")),
		)
		.child(slots)
}

/// One slot: the mark of what it holds. The one in hand is printed on paper.
fn chip(words: &dyn Messages, thumbs: &Thumbs, index: usize, art: Option<ArtSkill>) -> Element {
	const SIDE: f32 = space::TARGET as f32;
	let name = slot_name(words, index, thumbs.weapon, art);
	let selected = index == thumbs.slot;
	let enabled = Arsenal::archetype_of(index) != Some(Archetype::Art) || art.is_some();
	let (ground, ink) = if !enabled {
		(KEY, ASH)
	} else if selected {
		(PAPER, KEY)
	} else {
		(KEY, PAPER)
	};
	let seed = seed_for("hunt-chip").wrapping_add(index as u32 * 31);
	let edge = Recipe::once(Mark::frame(SIDE, SIDE, 1.5), seed);
	let plate = Plate::new(SIDE, SIDE).stroke(
		&Recipe::once(
			Mark::hatch_box(3.0, 3.0, SIDE - 6.0, SIDE - 6.0, 5.0, 60),
			seed.wrapping_add(1),
		),
		Ink::Current,
		1.0,
	);
	let plate = if enabled {
		plate.stroke(&edge, ink, stroke::SLIP)
	} else {
		plate.dashed(&edge, ink, stroke::SLIP, 4.0, 4.0)
	};
	let semantics = words.hunt_slot_semantics(&name, index as i64 + 1);
	let mut chip = Pressable(semantics.clone())
		.class(format!(
			"relative w-[{SIDE}px] h-[{SIDE}px] items-center justify-center bg-[{}] text-[#00000000] active:text-[{}]",
			ground.hex(),
			ink.hex()
		))
		.test_id(format!("hunt-slot-{index}"))
		.accessibility_label(semantics)
		.aria_selected(selected)
		.enabled(enabled && thumbs.touchable)
		.child(plate.over())
		.child(super::slots::mark(index, thumbs.weapon, art, ink));
	if enabled && thumbs.touchable {
		let on_slot = thumbs.on_slot;
		chip = chip.on_press(move || on_slot(index));
	}
	chip.into_view()
}

#[cfg(test)]
mod tests {
	use reapers_rules::Difficulty;
	use reapers_rules::HuntLoadout;
	use reapers_rules::HuntPlan;
	use reapers_rules::HuntStats;
	use reapers_rules::market_listings;

	use super::*;
	use crate::l10n::En;

	fn sim() -> HuntSim {
		let nft = market_listings()[0];
		HuntSim::new(
			7,
			nft.collection.vessel(),
			nft.rarity(),
			nft.rarity().ward(),
			&HuntStats::derive(&HuntLoadout::BORROWED, 1.0).unwrap(),
			HuntPlan::OPEN,
			Difficulty::default(),
		)
		.unwrap()
	}

	#[test]
	fn fire_and_the_weapon_rail_are_controls_the_phone_can_press() {
		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;
		let tester = WidgetTester::new(
			|| {
				let sim = sim();
				View().class("relative w-full h-screen").child(controls(
					&En,
					&Thumbs {
						sim: &sim,
						slot: 0,
						carried: [true; 4],
						weapon: WeaponKind::Scythe,
						spot: BONE,
						aim: -sim.pose().direction(),
						touchable: true,
						on_fire: || {},
						on_slot: |_| {},
					},
				))
			},
			390.0,
			844.0,
		)
		.unwrap();
		for id in ["hunt-fire", "hunt-slot-0", "hunt-slot-1", "hunt-slot-2"] {
			assert_eq!(
				tester.find(&Finder::test_id(id)).unwrap().kind,
				leptoskit::native::NativeKind::Pressable,
				"{id} must generate a native press even when the crosshair misses"
			);
		}
	}

	#[test]
	fn every_word_over_the_room_holds_over_the_brightest_room() {
		let white = Rgb(255, 255, 255);
		// Every colour the HUD paints words in, and the extremes a reaper's
		// light could reach.
		let colours = [
			BONE,
			ASH,
			WOUND,
			ORB_GOLD,
			white,
			Rgb(0, 0, 0),
			Rgb(0, 0, 255),
			Rgb(255, 0, 0),
			Rgb(0x7A, 0x3C, 0xFF),
			Rgb(0xC8, 0xFF, 0x6A),
		];
		for under in [KEY] {
			let worst = under.lerp(white, 1.0 - GROUND_ALPHA);
			for colour in colours {
				let words = legible(colour, under);
				let ratio = contrast(words, worst);
				assert!(ratio >= LEGIBLE, "{colour:?} on {under:?}: {ratio:.2}");
			}
		}
		assert_eq!(SCRIM, format!("bg-[{}]", KEY.hex_alpha(GROUND_ALPHA)));
		assert_eq!(legible(BONE, KEY), BONE, "bone needs no lifting");
		assert_eq!(legible(ORB_GOLD, KEY), ORB_GOLD, "nor does gold on ink");
		assert!((contrast(BONE, KEY) - contrast(KEY, BONE)).abs() < 1e-12);
	}

	#[test]
	fn a_finger_turns_the_view_and_holds_orb_only_on_its_side() {
		let mut controller = HuntController::new(super::super::controller::Fight::Hunt(sim()));
		let mut look = LivePose::default();
		let ahead = look.pose().forward;
		steer(
			Gesture::Down { x: 0.8, y: 0.9 },
			&mut look,
			0.01,
			Some(&mut controller),
		);
		assert!(!controller.orb_held(), "FIRE's side is not ORB's");
		steer(
			Gesture::Down { x: 0.1, y: 0.9 },
			&mut look,
			0.01,
			Some(&mut controller),
		);
		assert!(controller.orb_held());
		steer(
			Gesture::Drag { dx: 40.0, dy: 0.0 },
			&mut look,
			0.01,
			Some(&mut controller),
		);
		let turned = look.pose().forward.angle_to(ahead);
		assert!((turned - 0.4).abs() < 1e-9, "{turned}");
		steer(Gesture::Up, &mut look, 0.01, Some(&mut controller));
		assert!(!controller.orb_held());
		// With no fight yet there is nothing to hold, and nothing breaks.
		steer(Gesture::Down { x: 0.1, y: 0.9 }, &mut look, 0.01, None);
		steer(Gesture::Up, &mut look, 0.01, None);
	}

	#[test]
	fn the_rail_names_the_four_slots_and_falls_back_to_no_art() {
		let words = En;
		let names: Vec<String> = (0..Arsenal::SLOTS)
			.map(|slot| slot_name(&words, slot, WeaponKind::Spear, None))
			.collect();
		assert_eq!(names[0], words.hunt_slot_pistol());
		assert_eq!(names[1], words.hunt_slot_knife());
		assert_eq!(names[2], words.weapon_spear());
		assert_eq!(names[3], words.hunt_slot_no_art());
		assert!(orb_area(0.1, 0.9));
		assert!(!orb_area(0.9, 0.9));
	}
}
