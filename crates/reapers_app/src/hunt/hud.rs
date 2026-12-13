//! The top of the screen in a fight: one paper slip that says what is being
//! fought, what is left of its ward and of the reaper's resolve, and under it
//! one line of words, whatever is most pressing. Nothing else in a hunt is
//! said in words over the room, so nothing is said over the husk or the hand.
//!
//! What it shows is read off the rules into a [`Status`], a plain value, so
//! that the screen is drawn again only when something on it changed.

use leptoskit::prelude::*;
use reapers_rules::Archetype;
use reapers_rules::Arsenal;
use reapers_rules::Art;
use reapers_rules::CaptureGrade;
use reapers_rules::CaptureRules;
use reapers_rules::Footing;
use reapers_rules::HuntEvent;
use reapers_rules::HuntPhase;
use reapers_rules::HuntRules;
use reapers_rules::HuntSim;
use reapers_rules::HuskMotionState;
use reapers_rules::HuskRing;
use reapers_rules::OrbBlock;
use reapers_rules::OrbStage;
use reapers_rules::OrbView;
use reapers_rules::Vec3;

use super::lessons::Prompt;
use super::overlay::Sight;
use super::overlay::ring_colour;
use crate::l10n::Messages;
use crate::lookups::gift_name;
use crate::platform;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::Rgb;
use crate::theme::Step;
use crate::theme::WOUND;
use crate::theme::seed_for;
use crate::theme::stroke;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;

/// Fresh feedback with its own lifetime. Routine hits are quieter than
/// changes of phase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Banner {
	pub text: String,
	pub strike: bool,
}

/// Feedback for an event the rules have already decided, or `None` when
/// the event needs no words.
pub fn banner_for(words: &(impl Messages + ?Sized), event: &HuntEvent) -> Option<Banner> {
	let text = match event {
		HuntEvent::GiftStirred(gift) => gift_name(words, *gift).to_owned(),
		HuntEvent::StalkEnded { ambush } => {
			if *ambush {
				words.hunt_ambush()
			} else {
				words.hunt_noticed()
			}
			.to_owned()
		}
		HuntEvent::Flinched { forgiven, .. } => {
			if *forgiven {
				words.hunt_steadfast()
			} else {
				words.hunt_flinched()
			}
			.to_owned()
		}
		HuntEvent::HeldFirm => words.hunt_held_firm().to_owned(),
		HuntEvent::Parried => words.hunt_parried().to_owned(),
		HuntEvent::Struck { .. } => words.hunt_struck().to_owned(),
		HuntEvent::Broken { .. } => words.hunt_broken().to_owned(),
		HuntEvent::Recovered { .. } => words.hunt_recovered().to_owned(),
		HuntEvent::ArtLanded { hit: false, .. } => words.hunt_art_missed().to_owned(),
		HuntEvent::ArtLanded {
			art: Art::Cinder, ..
		} => words.hunt_burning().to_owned(),
		HuntEvent::ArtLanded { art: Art::Rime, .. } => words.hunt_frozen().to_owned(),
		HuntEvent::ArtLanded { art: Art::Gale, .. } => words.hunt_gusted().to_owned(),
		HuntEvent::IceShattered => words.hunt_shattered().to_owned(),
		HuntEvent::HitLanded { damage, seal, .. } => {
			let damage = damage.round() as i64;

			if seal.is_some() {
				words.hunt_hit_seal(damage)
			} else {
				words.hunt_hit(damage)
			}
		}
		HuntEvent::Missed(_) => words.hunt_missed().to_owned(),
		HuntEvent::OrbBrokeFree(_) => words.hunt_orb_broke_free().to_owned(),
		HuntEvent::OrbMissed => words.hunt_orb_missed().to_owned(),
		HuntEvent::HuskCaptured(_) => words.hunt_captured().to_owned(),
		HuntEvent::OrbThrown { .. }
		| HuntEvent::OrbImpact { .. }
		| HuntEvent::OrbAbsorbed
		| HuntEvent::OrbLanded
		| HuntEvent::OrbPulse(_)
		| HuntEvent::ArtThrown(_)
		| HuntEvent::WeaponDrawn(_)
		| HuntEvent::ShotFired { .. }
		| HuntEvent::ReloadStarted
		| HuntEvent::ReloadJammed
		| HuntEvent::ReloadFinished { .. }
		| HuntEvent::DiveStarted(_)
		| HuntEvent::DiveEnded
		| HuntEvent::Leapt(_)
		| HuntEvent::SealOpened(_)
		| HuntEvent::ShriekWindup
		| HuntEvent::ShriekBegan
		| HuntEvent::ChargeBegan
		| HuntEvent::Relocating
		| HuntEvent::HuskEscaped(_) => return None,
	};
	Some(Banner {
		text,
		strike: matches!(event, HuntEvent::HitLanded { .. } | HuntEvent::Missed(_)),
	})
}

/// What the player's hand feels for an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knock {
	/// A light tick: a shot, a throw, a pulse.
	Tap,
	/// A heavy blow: a stab or a swing landing, a parry, a jam, a kill.
	Thud,
	/// Two ticks: a perfect reload.
	DoubleTap,
	/// Two beats: the orb held.
	Heartbeat,
}

/// How hard `event` knocks in the player's hand: the phone is the weapon,
/// so what the weapon meets should be felt.
pub const fn knock_of(event: &HuntEvent) -> Option<Knock> {
	use reapers_rules::Archetype;
	Some(match event {
		HuntEvent::HuskCaptured(_) => Knock::Heartbeat,
		HuntEvent::ReloadFinished { perfect: true } => Knock::DoubleTap,
		HuntEvent::HitLanded {
			empowered: true, ..
		}
		| HuntEvent::HitLanded {
			weapon: Archetype::Blade | Archetype::Heavy,
			..
		}
		| HuntEvent::ShriekBegan
		| HuntEvent::Parried
		| HuntEvent::Broken { .. }
		| HuntEvent::HuskEscaped(_)
		| HuntEvent::ArtLanded { hit: true, .. }
		| HuntEvent::IceShattered
		| HuntEvent::Flinched { .. }
		| HuntEvent::Struck { .. }
		| HuntEvent::ReloadJammed
		| HuntEvent::OrbImpact { .. }
		| HuntEvent::OrbBrokeFree(_) => Knock::Thud,
		HuntEvent::StalkEnded { .. }
		| HuntEvent::HeldFirm
		| HuntEvent::ChargeBegan
		| HuntEvent::ArtThrown(_)
		| HuntEvent::HitLanded { .. }
		| HuntEvent::Missed(_)
		| HuntEvent::ShotFired { .. }
		| HuntEvent::DiveStarted(_)
		| HuntEvent::OrbThrown { .. }
		| HuntEvent::OrbPulse(_) => Knock::Tap,
		_ => return None,
	})
}

/// Plays the knock for `event` through the device's motor, if it has one.
pub fn knock_for(event: &HuntEvent) {
	/// The time between the two beats of a heartbeat or a double tick.
	const BEAT: std::time::Duration = std::time::Duration::from_millis(80);
	match knock_of(event) {
		Some(Knock::Tap) => platform::tap(),
		Some(Knock::Thud) => platform::thud(),
		Some(Knock::DoubleTap) => {
			platform::tap();
			platform::spawn(async {
				if platform::sleep(BEAT).await {
					platform::tap();
				}
			});
		}
		Some(Knock::Heartbeat) => {
			platform::thud();
			platform::spawn(async {
				if platform::sleep(BEAT).await {
					platform::thud();
				}
			});
		}
		None => {}
	}
}

/// The meter under the line, when the phase has one.
#[derive(Clone, Debug, PartialEq)]
pub enum Gauge {
	/// How steady the phone is while the husk shrieks.
	Steadiness { fraction: f64, steady: bool },
	/// What is left of the window to land an orb.
	Broken { fraction: f64 },
}

/// What a line is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
	/// The fight waits on the player, and this is how to go on.
	Pause,
	/// Fresh feedback: a turn of the fight, or a blow.
	Banner,
	/// What the husk, an orb or the sight is doing.
	Caption,
	/// What a first practice teaches.
	Lesson,
	/// What to do now.
	Prompt,
}

impl Voice {
	const fn test_id(self) -> &'static str {
		match self {
			Self::Pause => "hunt-pause-guidance",
			Self::Banner => "hunt-banner",
			Self::Caption => "hunt-caption",
			Self::Lesson => "hunt-lesson",
			Self::Prompt => "hunt-prompt",
		}
	}
}

/// The one line of words over a fight. There is one slot for words, under
/// the top slip, where nothing stands over the husk or the hand, and what is
/// most pressing takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
	pub text: String,
	pub voice: Voice,
	/// Whether it is set large: a turn of the fight, or a shout.
	pub loud: bool,
	/// The signal the line explains, marked beside its words.
	pub signal: Option<Rgb>,
}

impl Line {
	fn quiet(text: impl Into<String>, voice: Voice) -> Self {
		Self {
			text: text.into(),
			voice,
			loud: false,
			signal: None,
		}
	}
}

/// Everything the top of a fight shows, read off the rules.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
	pub title: String,
	/// Seconds left of the fight, once it has begun.
	pub seconds: Option<i64>,
	pub ward: f64,
	pub resolve: i64,
	pub resolve_max: i64,
	pub gauge: Option<Gauge>,
	pub line: Option<Line>,
}

/// What [`status`] is told besides the rules' own state.
pub struct Telling<'a> {
	/// How fast the phone turns.
	pub turn_speed: f64,
	/// Whether the view follows the phone rather than a drag.
	pub follows_device: bool,
	/// Where the crosshair points.
	pub aim: Vec3,
	pub banner: Option<Banner>,
	/// What a first practice teaches now.
	pub lesson: Option<Prompt>,
	/// What to do to go on, while the fight waits.
	pub pause: Option<&'a str>,
	/// What to say once this reaper's own part is over.
	pub afterword: &'a str,
}

/// How long the line keeps saying how an orb ended, in ticks.
const ORB_AFTERWORD_TICKS: i64 = 60;

/// Whether `orb`'s story is still being told: in the air, holding the husk,
/// or just ended. The rules keep the last orb for the rest of the hunt.
pub fn orb_told(orb: &OrbView) -> bool {
	let ended = match orb.stage {
		OrbStage::BrokeFree => {
			let pulse = orb.broke_free_on.unwrap_or(1).clamp(1, 3);
			CaptureRules::PULSE_TICKS[pulse as usize - 1]
		}
		OrbStage::Missed => CaptureRules::IMPACT_TICK,
		_ => return true,
	};
	orb.ticks < ended + ORB_AFTERWORD_TICKS
}

/// The orb's story, while one is being told.
fn orb_story(words: &(impl Messages + ?Sized), sim: &HuntSim) -> Option<String> {
	let orb = sim.orb().filter(orb_told)?;
	Some(match orb.stage {
		OrbStage::Flight => words.hunt_orb_flight().to_owned(),
		OrbStage::Drawing => words.hunt_orb_drawing().to_owned(),
		OrbStage::Falling => words.hunt_orb_falling().to_owned(),
		OrbStage::Pulsing => words.hunt_orb_pulse(orb.pulses.max(1)),
		OrbStage::Breath => words.hunt_orb_breath().to_owned(),
		OrbStage::Captured => {
			match orb.grade {
				CaptureGrade::Excellent => words.hunt_throw_excellent().to_owned(),
				CaptureGrade::Great => words.hunt_throw_great().to_owned(),
				CaptureGrade::Plain => words.hunt_throw_plain().to_owned(),
			}
		}
		OrbStage::BrokeFree => words.hunt_orb_broke_free().to_owned(),
		OrbStage::Missed => words.hunt_orb_missed().to_owned(),
	})
}

/// Whether a room's walker is visibly gathering for or in a leap: the
/// moment its landing opens every seal in view to a held crosshair.
fn leap_in_view(sim: &HuntSim) -> bool {
	let gathering = sim.pose().locomotion.is_some_and(|locomotion| {
		matches!(
			locomotion.state,
			HuskMotionState::Crouch | HuskMotionState::Air
		)
	});

	gathering && !sim.husk_hidden()
}

/// What to do now, when nothing is more pressing.
fn prompt<'a>(words: &(impl Messages + ?Sized), sim: &HuntSim, told: &Telling<'a>) -> &'a str {
	let any_seal_open = (0..sim.vessel().seals().len()).any(|seal| sim.seal_open(seal));
	let gun = Arsenal::archetype_of(sim.selected_slot()) == Some(Archetype::Gun);
	match sim.phase() {
		HuntPhase::Stalk if told.turn_speed > HuntRules::STARTLE_SPEED => {
			words.hunt_prompt_too_fast()
		}
		HuntPhase::Stalk if sim.steadiness() > 0.05 => words.hunt_prompt_steady(),
		HuntPhase::Stalk if told.follows_device => words.hunt_prompt_stalk(),
		HuntPhase::Stalk => words.hunt_prompt_stalk_drag(),
		HuntPhase::Fight if sim.footing() == Footing::Hidden && !sim.leaping() => {
			words.hunt_prompt_hidden()
		}
		HuntPhase::Fight if sim.footing() == Footing::Ledge && !sim.leaping() => {
			words.hunt_prompt_perched()
		}
		HuntPhase::Fight if sim.stunned() => words.hunt_prompt_stunned(),
		HuntPhase::Fight if sim.orb_block().is_none() => words.hunt_prompt_throw(),
		HuntPhase::Fight if gun && sim.rounds() == 0 && !sim.reloading() => {
			words.hunt_teach_empty()
		}
		HuntPhase::Fight if sim.orb_block() == Some(OrbBlock::LowSoul) => {
			words.hunt_prompt_low_soul()
		}
		HuntPhase::Fight if any_seal_open => words.hunt_prompt_seals(),
		HuntPhase::Fight if leap_in_view(sim) => words.hunt_prompt_track_leap(),
		HuntPhase::Fight => words.hunt_prompt_fire(),
		HuntPhase::Windup => words.hunt_prompt_windup(),
		HuntPhase::Shriek => words.hunt_prompt_hold(),
		HuntPhase::Charge => words.hunt_prompt_charge(),
		HuntPhase::Broken => words.hunt_prompt_broken(),
		HuntPhase::Capture => words.hunt_prompt_capture(),
		HuntPhase::Absorbed | HuntPhase::Escaped => told.afterword,
	}
}

/// The words for the two states of the sight its shape does not explain.
pub fn sight_words(words: &(impl Messages + ?Sized), sight: Sight) -> Option<&str> {
	match sight {
		Sight::Seal => Some(words.hunt_sight_seal()),
		Sight::TooFar => Some(words.hunt_sight_too_far()),
		Sight::Off | Sight::On => None,
	}
}

/// The one line a fight says now, most pressing first: how to go on while it
/// waits; a turn of the fight; a husk about to strike; an orb's story; a
/// lesson; the blow just struck; what the sight rests on; what to do.
fn line(words: &(impl Messages + ?Sized), sim: &HuntSim, told: &Telling) -> Option<Line> {
	if let Some(pause) = told.pause {
		return Some(Line::quiet(pause, Voice::Pause));
	}
	let phase = sim.phase();
	let fighting = matches!(phase, HuntPhase::Fight | HuntPhase::Charge);
	// A routine hit is said only while there is something to hit.
	let banner = told
		.banner
		.as_ref()
		.filter(|banner| !banner.strike || fighting);
	if let Some(banner) = banner.filter(|banner| !banner.strike) {
		return Some(Line {
			loud: true,
			..Line::quiet(&banner.text, Voice::Banner)
		});
	}
	let prompt = prompt(words, sim, told);
	let ring = sim.ring();
	if phase == HuntPhase::Charge || phase == HuntPhase::Shriek {
		return Some(Line {
			loud: true,
			signal: (phase == HuntPhase::Charge).then(|| ring_colour(ring)),
			..Line::quiet(prompt, Voice::Prompt)
		});
	}
	if let Some(story) = orb_story(words, sim) {
		return Some(Line::quiet(story, Voice::Caption));
	}
	let warning = match ring {
		HuskRing::DrawingBreath => Some(words.hunt_ring_drawing_breath()),
		HuskRing::Charging => Some(words.hunt_ring_charging()),
		HuskRing::Open | HuskRing::Stunned | HuskRing::Weakened => None,
	};
	if phase != HuntPhase::Stalk
		&& let Some(warning) = warning
	{
		return Some(Line {
			signal: Some(ring_colour(ring)),
			..Line::quiet(warning, Voice::Caption)
		});
	}
	let taught = matches!(
		phase,
		HuntPhase::Fight | HuntPhase::Windup | HuntPhase::Broken
	);
	if let Some(lesson) = told.lesson.filter(|_| taught) {
		return Some(Line::quiet(lesson.text(words), Voice::Lesson));
	}
	if let Some(banner) = banner {
		return Some(Line::quiet(&banner.text, Voice::Banner));
	}
	if phase == HuntPhase::Fight
		&& let Some(sight) = sight_words(words, Sight::of(sim, told.aim))
	{
		return Some(Line::quiet(sight, Voice::Caption));
	}
	// The ring's own signal, beside the words that say what it means.
	let signal = matches!(ring, HuskRing::Stunned | HuskRing::Weakened) && fighting;
	(!prompt.is_empty()).then(|| {
		Line {
			signal: signal.then(|| ring_colour(ring)),
			..Line::quiet(prompt, Voice::Prompt)
		}
	})
}

/// Rounds a fraction to a hundredth, so that the ledger is drawn again
/// only when a meter moves by one.
fn step(fraction: f64) -> f64 {
	(fraction.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

/// What the top of the fight shows for `sim`, as `told`.
pub fn status(
	words: &(impl Messages + ?Sized),
	title: &str,
	sim: &HuntSim,
	told: &Telling,
) -> Status {
	let phase = sim.phase();
	let stats = sim.stats();
	let gauge = match phase {
		HuntPhase::Shriek => {
			Some(Gauge::Steadiness {
				fraction: step(told.turn_speed / stats.flinch_speed),
				steady: told.turn_speed <= stats.flinch_speed,
			})
		}
		HuntPhase::Broken if sim.broken_ticks() > 0 => {
			Some(Gauge::Broken {
				fraction: step(sim.broken_ticks_left() as f64 / sim.broken_ticks() as f64),
			})
		}
		_ => None,
	};
	Status {
		title: title.to_owned(),
		seconds: (phase != HuntPhase::Stalk && !sim.is_over())
			.then(|| (sim.fight_ticks_left() + HuntRules::TICK_RATE - 1) / HuntRules::TICK_RATE),
		ward: step(if sim.ward_max() > 0.0 {
			sim.ward() / sim.ward_max()
		} else {
			0.0
		}),
		resolve: sim.resolve(),
		resolve_max: stats.resolve,
		gauge,
		line: line(words, sim, told),
	}
}

/// The box a paper slip's rough edge is drawn in before it is stretched over
/// the slip, and how far the edge is pulled past its corners.
const SLIP: (f32, f32) = (280.0, 40.0);
const SLIP_OVER: f32 = 2.0;

/// Opaque paper with a rough key edge at an explicit `width × height` aspect
/// so small tags (such as the weapon slip) keep 1:1 unstretched border weight.
pub fn paper_slip_sized(seed: &str, width: f32, height: f32) -> Element {
	View()
		.class(format!("relative bg-[{}]", PAPER.hex()))
		.child(
			Plate::new(width, height)
				.stroke(
					&Recipe::twice(Mark::frame(width, height, SLIP_OVER), seed_for(seed)),
					KEY,
					stroke::SLIP,
				)
				.over(),
		)
}

/// Opaque paper with a rough key edge, for `children` in key: what every
/// word of a hunt is set on (art bible §8). `seed` draws its edge.
pub fn paper_slip(seed: &str) -> Element {
	let (width, height) = SLIP;
	paper_slip_sized(seed, width, height)
}

/// How wide the ward's meter is drawn, and how tall.
const METER: (f32, f32) = (104.0, 11.0);

/// What is left of `fraction`, hatched in key on the slip's paper, in a box
/// as wide as its parent.
fn hatched(fraction: f64, seed: u32) -> Element {
	let (width, height) = METER;
	let mut plate = Plate::new(width, height);
	let left = fraction.clamp(0.0, 1.0) as f32 * width;
	if left > 1.0 {
		plate = plate.stroke(
			&Recipe::once(
				Mark::hatch_box(0.0, 0.0, left, height, 2.4, 60),
				seed.wrapping_add(1),
			),
			KEY,
			1.1,
		);
	}
	plate
		.stroke(
			&Recipe::once(Mark::frame(width, height, 1.5), seed),
			KEY,
			stroke::METER,
		)
		.over()
}

/// The marks of resolve: whole ones in key, lost ones an empty ring struck
/// in wound.
fn resolve_marks(words: &(impl Messages + ?Sized), resolve: i64, most: i64) -> Element {
	const PITCH: f32 = 15.0;
	const HEIGHT: f32 = 14.0;
	const RADIUS: f32 = 4.8;
	let seed = seed_for("hunt-resolve");
	let mut plate = Plate::new(PITCH * most.max(1) as f32, HEIGHT);
	for mark in 0..most {
		let at = PITCH * (mark as f32 + 0.5);
		let ring = Recipe::once(
			Mark::circle(at, HEIGHT / 2.0, RADIUS),
			seed.wrapping_add(mark as u32),
		);
		plate = if mark < resolve {
			let whole = Mark::waxing(at, HEIGHT / 2.0, RADIUS, 1.0);
			plate
				.fill(&Recipe::once(whole, seed), KEY)
				.stroke(&ring, KEY, stroke::LINK)
		} else {
			let strike = Mark::line(at - 6.0, HEIGHT - 2.0, at + 6.0, 2.0);
			plate.stroke(&ring, KEY, stroke::METER).stroke(
				&Recipe::once(strike, seed.wrapping_add(mark as u32)),
				WOUND,
				stroke::EMPHASIS,
			)
		};
	}
	View()
		.role(leptoskit::native::Role::Img)
		.accessibility_label(words.hunt_resolve_of(resolve, most))
		.child(plate.sized())
}

/// The top slip: the way out, what is being fought and the clock, and under
/// them what is left of its ward and of the reaper's resolve.
fn top_slip(
	words: &(impl Messages + ?Sized),
	status: &Status,
	on_leave: Option<Box<dyn Fn() + Send + Sync>>,
) -> Element {
	let mut first = View().class("flex-row items-center gap-2").child(
		View()
			.class("flex-1 min-w-0")
			.child(body(status.title.clone(), Step::S3.size(), KEY).class("truncate")),
	);
	if let Some(seconds) = status.seconds {
		first = first.child(figure(words.hunt_seconds(seconds), Step::S3.size(), KEY));
	}
	let ward = format!("{:.0}%", status.ward * 100.0);
	let second = View()
		.class("flex-row items-center gap-2")
		.child(crate::ui::label(words.hunt_ward(), Step::S2.size(), KEY))
		.child(
			View()
				.class(format!(
					"relative flex-1 max-w-[{}px] h-[{}px]",
					METER.0 * 1.5,
					METER.1
				))
				.role(leptoskit::native::Role::Meter)
				.accessibility_label(words.hunt_ward().to_owned())
				.aria_value_now(status.ward * 100.0)
				.aria_value_min(0.0)
				.aria_value_max(100.0)
				.aria_value_text(ward)
				.child(hatched(status.ward, seed_for("hunt-ward"))),
		)
		.child(View().class("flex-1"))
		.child(resolve_marks(words, status.resolve, status.resolve_max));
	let mut slip = paper_slip("hunt-top")
		.class("flex-row items-center pl-1 pr-3 gap-2 min-h-[52px]")
		.test_id("hunt-top");
	if let Some(leave) = on_leave {
		slip = slip.child(leave_button(words, leave)).child(leave_rule());
	} else {
		slip = slip.child(View().class("w-2"));
	}
	slip.child(
		View()
			.class("flex-1 min-w-0 gap-1 py-1")
			.child(first)
			.child(second),
	)
}

/// Hand-drawn vertical key rule separating the retreat arrow from the husk
/// readout on dense combat and scanning slips.
pub fn leave_rule() -> Element {
	let stroke = Recipe::once(Mark::line(2.0, 2.0, 2.0, 26.0), seed_for("hunt-leave-rule"));
	View()
		.class("relative w-[4px] h-[28px] shrink-0")
		.aria_hidden(true)
		.child(
			Plate::new(4.0, 28.0)
				.stroke(&stroke, KEY, stroke::DIVIDER)
				.over(),
		)
}

/// Exact spacer matching [`leave_button`] + [`leave_rule`] inside `Stage::Tracing`'s
/// `scan()` panel so the floating retreat control never overlaps scan copy.
pub fn leave_spacer() -> Element {
	View()
		.class("flex-row items-center gap-2 shrink-0")
		.aria_hidden(true)
		.child(View().class("w-[44px] h-[44px] shrink-0"))
		.child(leave_rule())
}

/// The way out of a hunt, on a paper slip: a compact 44×44 arrow reusing the
/// kit's `BackButton` with key-on-paper polarity and explicit `"Retreat"`
/// accessibility name so long husk titles and the fight clock stay unobstructed.
pub fn leave_button(
	words: &(impl Messages + ?Sized),
	leave: impl Fn() + Send + Sync + 'static,
) -> Element {
	View().class("shrink-0 self-center").child(
		crate::ui::kit::BackButton::new()
			.on_paper()
			.accessibility_label(words.hunt_retreat())
			.test_id("hunt-retreat")
			.on_press(leave),
	)
}

/// The line, on a slip of its own.
fn line_slip(line: &Line) -> Element {
	let set = if line.loud {
		let size = crate::theme::fit_display_line(&line.text, 316.0, Step::S6);
		crate::ui::display_words(line.text.clone(), size, KEY)
	} else {
		body(line.text.clone(), Step::S3.size(), KEY)
	};
	let mut slip = paper_slip("hunt-line")
		.class("max-w-[340px] flex-row items-center gap-2 px-3 py-1")
		.test_id(line.voice.test_id())
		.aria_live(leptoskit::native::Live::Polite);
	if let Some(signal) = line.signal {
		// On paper slips, keep signal fills strictly in Wound (threat) or Key
		// (opening) so nothing off-palette or low-contrast touches cream paper.
		let fill = if signal == WOUND { WOUND } else { KEY };
		slip = slip.child(
			Plate::new(14.0, 14.0)
				.fill(&Recipe::once(Mark::waxing(7.0, 7.0, 5.0, 1.0), 0), fill)
				.stroke(
					&Recipe::once(Mark::circle(7.0, 7.0, 5.4), seed_for("hunt-signal")),
					KEY,
					stroke::EMPHASIS,
				)
				.sized(),
		);
	}
	slip.child(
		View()
			.class("shrink min-w-0")
			.child(set.class("text-center")),
	)
}

/// The phase's meter, on a slip of its own: how steady the phone is, or
/// what is left of the window.
fn gauge_slip(words: &(impl Messages + ?Sized), gauge: &Gauge) -> Element {
	let (name, fraction) = match gauge {
		Gauge::Steadiness { fraction, steady } => {
			(
				if *steady {
					words.hunt_motion_steady()
				} else {
					words.hunt_motion_unsteady()
				},
				*fraction,
			)
		}
		Gauge::Broken { fraction } => (words.hunt_broken_window(), *fraction),
	};
	let pct = format!("{:.0}%", fraction.clamp(0.0, 1.0) * 100.0);
	paper_slip("hunt-gauge")
		.class("flex-row items-center gap-3 px-3 py-1")
		.role(leptoskit::native::Role::Meter)
		.accessibility_label(name.to_owned())
		.aria_value_now(fraction.clamp(0.0, 1.0) * 100.0)
		.aria_value_min(0.0)
		.aria_value_max(100.0)
		.aria_value_text(pct)
		.test_id("hunt-gauge")
		.child(crate::ui::label(name, Step::S2.size(), KEY).aria_hidden(true))
		.child(
			View()
				.class(format!("relative w-[{}px] h-[{}px]", METER.0, METER.1))
				.aria_hidden(true)
				.child(hatched(fraction, seed_for("hunt-gauge"))),
		)
}

/// The top of a fight: the top slip, whoever else is in the fight
/// (`company`), then the one line of words and the phase's meter. Nothing
/// hangs lower: below it is the husk's, then the hand's and the thumbs'.
/// `on_leave` adds a retreat button to the slip.
pub fn status_view(
	words: &(impl Messages + ?Sized),
	status: &Status,
	company: Option<Element>,
	on_leave: Option<Box<dyn Fn() + Send + Sync>>,
) -> Element {
	let mut column = View()
		.class("px-4 pt-3 gap-2")
		.test_id("hunt-status")
		.child(top_slip(words, status, on_leave));
	if let Some(company) = company {
		column = column.child(company);
	}
	if let Some(line) = &status.line {
		column = column.child(View().class("items-center").child(line_slip(line)));
	}
	if let Some(gauge) = &status.gauge {
		column = column.child(View().class("items-center").child(gauge_slip(words, gauge)));
	}
	at_top(column)
}

/// `content` under the top safe area. Its own padding goes on `content`: one
/// box cannot be padded by the safe area and by a step of the scale as well.
pub fn at_top(content: Element) -> Element {
	View()
		.class("absolute left-0 right-0 top-0 pt-safe")
		.child(content)
}

#[cfg(test)]
mod tests {
	use reapers_rules::Difficulty;
	use reapers_rules::EscapeCause;
	use reapers_rules::HuntInput;
	use reapers_rules::HuntLoadout;
	use reapers_rules::HuntPlan;
	use reapers_rules::HuntStats;
	use reapers_rules::RoomCell;
	use reapers_rules::RoomGrid;
	use reapers_rules::Vessel;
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

	/// Holds the sight on the husk until `until`.
	fn hunted(sim: &mut HuntSim, until: impl Fn(&HuntSim) -> bool) {
		while !until(sim) {
			let input = HuntInput::still(sim.pose().direction(), 0.0);
			sim.step(&input);
			assert!(sim.tick() < 60 * 120, "it comes in time");
		}
	}

	fn found(sim: &mut HuntSim) {
		hunted(sim, |sim| sim.phase() != HuntPhase::Stalk);
	}

	/// A hunt in a bare room with a desk and a chair beside it: a walker
	/// near the chair has somewhere to leap from the first amble on.
	fn room_sim(seed: i64) -> HuntSim {
		const WIDTH: usize = 80;
		const DEPTH: usize = 60;
		/// A rectangle of the grid: its left and near cells, and its size.
		type Rect = (usize, usize, usize, usize);
		const DESK: Rect = (34, 45, 12, 6);
		const CHAIR: Rect = (30, 46, 4, 4);

		let mut cells = vec![RoomCell::walkable(0).byte(); WIDTH * DEPTH];
		for (rect, level) in [(DESK, 2), (CHAIR, 1)] {
			for z in rect.1..rect.1 + rect.3 {
				for x in rect.0..rect.0 + rect.2 {
					cells[z * WIDTH + x] = RoomCell::walkable(level).byte();
				}
			}
		}

		let nft = market_listings()[0];
		let grid = RoomGrid::new(
			145,
			0,
			0,
			WIDTH as u8,
			DEPTH as u8,
			(WIDTH / 2) as u8,
			(DEPTH / 3) as u8,
			vec![0, 45, 75],
			cells,
		);

		HuntSim::new(
			seed,
			Vessel::Penguin,
			nft.rarity(),
			nft.rarity().ward(),
			&HuntStats::derive(&HuntLoadout::BORROWED, 1.0).unwrap(),
			HuntPlan {
				room: Some(grid),
				..HuntPlan::new(0, 6000)
			},
			Difficulty::default(),
		)
		.unwrap()
	}

	fn telling() -> Telling<'static> {
		Telling {
			turn_speed: 0.0,
			follows_device: true,
			aim: Vec3::new(0.0, -1.0, 0.0),
			banner: None,
			lesson: None,
			pause: None,
			afterword: "",
		}
	}

	fn said(sim: &HuntSim, told: &Telling) -> Line {
		status(&En, "A husk", sim, told).line.expect("a line")
	}

	fn banner(strike: bool) -> Banner {
		Banner {
			text: "said".to_owned(),
			strike,
		}
	}

	#[test]
	fn a_hit_is_quiet_and_a_phase_change_is_loud() {
		let words = En;
		let hit = banner_for(
			&words,
			&HuntEvent::HitLanded {
				weapon: reapers_rules::Archetype::Gun,
				damage: 6.4,
				cadence: 1,
				critical: false,
				empowered: false,
				seal: None,
				cleaved: Vec::new(),
			},
		)
		.unwrap();
		assert!(hit.strike);
		assert_eq!(hit.text, words.hunt_hit(6));
		let broken = banner_for(&words, &HuntEvent::Broken { window_ticks: 300 }).unwrap();
		assert!(!broken.strike);
		assert_eq!(
			banner_for(&words, &HuntEvent::HuskEscaped(EscapeCause::Time)),
			None
		);
	}

	#[test]
	fn a_blade_lands_heavier_in_the_hand_than_a_shot() {
		let hit = |weapon| {
			HuntEvent::HitLanded {
				weapon,
				damage: 6.0,
				cadence: 1,
				critical: false,
				empowered: false,
				seal: None,
				cleaved: Vec::new(),
			}
		};
		assert_eq!(
			knock_of(&hit(reapers_rules::Archetype::Gun)),
			Some(Knock::Tap)
		);
		assert_eq!(
			knock_of(&hit(reapers_rules::Archetype::Blade)),
			Some(Knock::Thud)
		);
		assert_eq!(
			knock_of(&HuntEvent::ReloadFinished { perfect: true }),
			Some(Knock::DoubleTap)
		);
		assert_eq!(
			knock_of(&HuntEvent::ReloadFinished { perfect: false }),
			None
		);
		assert_eq!(knock_of(&HuntEvent::ReloadJammed), Some(Knock::Thud));
	}

	#[test]
	fn a_stalk_asks_for_stillness_and_says_how_to_look() {
		let words = En;
		let sim = sim();
		let still = status(&words, "A husk", &sim, &telling());
		assert_eq!(still.seconds, None, "the clock starts with the fight");
		assert_eq!(still.ward, 1.0);
		let line = still.line.unwrap();
		assert_eq!(
			(line.text.as_str(), line.voice),
			(words.hunt_prompt_stalk(), Voice::Prompt)
		);
		let dragged = Telling {
			follows_device: false,
			..telling()
		};
		assert_eq!(said(&sim, &dragged).text, words.hunt_prompt_stalk_drag());
		let hurried = Telling {
			turn_speed: 9.0,
			..telling()
		};
		assert_eq!(said(&sim, &hurried).text, words.hunt_prompt_too_fast());
	}

	#[test]
	fn a_visible_leap_asks_to_be_tracked_and_its_landing_lights_the_seals() {
		let words = En;

		for seed in 0..64 {
			let mut sim = room_sim(seed);
			found(&mut sim);
			let mut tracked = false;

			for _ in 0..4000 {
				let aim = sim.pose().direction();
				sim.step(&HuntInput::still(aim, 0.0));

				let gathering = sim.phase() == HuntPhase::Fight
					&& !sim.husk_hidden()
					&& sim.pose().locomotion.is_some_and(|locomotion| {
						matches!(
							locomotion.state,
							HuskMotionState::Crouch | HuskMotionState::Air
						)
					});

				if gathering && !matches!(sim.ring(), HuskRing::DrawingBreath | HuskRing::Charging)
				{
					let line = said(&sim, &telling());

					if line.text == words.hunt_prompt_track_leap() {
						assert_eq!(line.voice, Voice::Prompt);
						tracked = true;
					}
				}

				if tracked && (0..sim.vessel().seals().len()).any(|seal| sim.seal_open(seal)) {
					assert_eq!(prompt(&words, &sim, &telling()), words.hunt_prompt_seals());
					return;
				}
			}
		}

		panic!("no seed's walker made a visible leap the reaper could track");
	}

	#[test]
	fn a_strike_is_said_only_while_there_is_something_to_strike() {
		let mut sim = sim();
		let struck = Telling {
			banner: Some(banner(true)),
			..telling()
		};
		assert_eq!(said(&sim, &struck).voice, Voice::Prompt);
		found(&mut sim);
		let line = said(&sim, &struck);
		assert_eq!((line.voice, line.loud), (Voice::Banner, false));
	}

	/// The slot is one line: each thing that could be said gives way to what
	/// is more pressing, and a warning is hidden by nothing but the fight
	/// itself turning or waiting.
	#[test]
	fn the_most_pressing_thing_takes_the_line() {
		let words = En;
		let mut sim = sim();
		found(&mut sim);
		assert_eq!(said(&sim, &telling()).voice, Voice::Prompt);
		let mut told = Telling {
			banner: Some(banner(true)),
			lesson: Some(Prompt::Fire),
			..telling()
		};
		let line = said(&sim, &told);
		assert_eq!(
			(line.text.as_str(), line.voice),
			(words.hunt_teach_fire(), Voice::Lesson)
		);
		told.banner = Some(banner(false));
		assert!(said(&sim, &told).loud, "a turn of the fight is loud");
		told.pause = Some("wait");
		assert_eq!(said(&sim, &told).voice, Voice::Pause);

		hunted(&mut sim, |sim| {
			matches!(sim.ring(), HuskRing::DrawingBreath | HuskRing::Charging)
		});
		(told.pause, told.banner) = (None, Some(banner(true)));
		let line = said(&sim, &told);
		assert_ne!(line.voice, Voice::Lesson, "no lesson hides a warning");
		assert!(line.signal.is_some(), "and its ring's colour is beside it");
	}

	#[test]
	fn an_ended_orb_is_told_for_a_moment_then_the_ring_again() {
		let mut orb = OrbView {
			thrown_at: 0,
			ticks: CaptureRules::IMPACT_TICK + 10,
			stage: OrbStage::Missed,
			grade: CaptureGrade::Plain,
			on_target: false,
			pulses: 0,
			target: Vec3::FORWARD,
			chance: None,
			broke_free_on: None,
		};
		assert!(orb_told(&orb));
		orb.ticks = CaptureRules::IMPACT_TICK + ORB_AFTERWORD_TICKS;
		assert!(!orb_told(&orb));
		orb.stage = OrbStage::BrokeFree;
		orb.broke_free_on = Some(2);
		orb.ticks = CaptureRules::PULSE_TICKS[1] + 1;
		assert!(orb_told(&orb));
		orb.stage = OrbStage::Pulsing;
		orb.ticks = 10_000;
		assert!(orb_told(&orb), "a story under way is always told");
	}

	#[test]
	fn every_state_of_the_sight_that_a_shape_cannot_explain_has_words() {
		let words = En;
		assert!(sight_words(&words, Sight::Seal).is_some());
		assert!(sight_words(&words, Sight::TooFar).is_some());
		assert!(sight_words(&words, Sight::On).is_none());
		assert!(sight_words(&words, Sight::Off).is_none());
	}
}
