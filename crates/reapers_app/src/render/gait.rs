//! How a husk carries itself over the ground: legs that keep step with the
//! ground it covers, the brace of a landing, the stretch of a take-off, the
//! tuck and reach of a leap, and where it looks.
//!
//! It reads the rules' [`HuskPose`] and nothing else, and decides nothing
//! about the hunt. [`super::husk::HuskRig`] puts what it works out on the
//! creature's own pivots, as part offsets the host eases between ticks.
//!
//! A stride is measured in ground, not time: the cycle moves on by the
//! distance the body covered over the length of one stride, so a planted
//! foot travels back exactly as fast as the body goes forward, and a body
//! that stops settles onto its feet where it stands.

use std::f64::consts::TAU;

use reapers_rules::Footing;
use reapers_rules::HuskMotionState;
use reapers_rules::HuskPose;
use reapers_rules::Vec3;
use reapers_rules::Vessel;

use super::husk::LIMB_MOST;
use super::spring::Spring;
use super::spring::inertia;

/// What a limb is to the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimbKind {
	/// A front leg, or a biped's leg.
	Fore,
	/// A hind leg.
	Hind,
	/// An arm or a flipper, which swings against the legs.
	Arm,
}

/// How a creature carries its weight, beyond keeping its feet on the ground.
///
/// These are not the rules' numbers: they are how the body in the print
/// answers a step, a leap or a wingbeat. A heavy knuckle-walker puts its
/// weight down and lets its head follow late; a bird is carried by its wing
/// stroke; a jointed body braces and settles instead of swaying.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
	/// How far the body drops as a foot or knuckle lands, as a share of its
	/// half height.
	pub weight: f64,
	/// How far it rises over the planted foot between steps, as a share of
	/// its half height.
	pub heave: f64,
	/// How far it rolls onto the planted side, in radians.
	pub shift: f64,
	/// How sharply the weight crosses from one side to the other: 1 is a
	/// slow transfer, 4 or more holds it on the planted side.
	pub transfer: f64,
	/// How far the head nods after a heavy contact, in radians.
	pub nod: f64,
	/// How far a long neck bends after the body, in radians.
	pub neck: f64,
	/// How far the ears trail the head, in radians.
	pub ears: f64,
	/// How far the body lurches forward on a contact, in radians.
	pub lurch: f64,
	/// 0 for an organic body, 1 for one whose joints brace and settle.
	pub jointed: f64,
	/// Whether the flippers answer the roll as a counterbalance.
	pub flippers: bool,
	/// Whether the wing stroke carries the body.
	pub wings: bool,
}

/// A body that carries itself like a plant or a stone.
const STILL: Motion = Motion {
	weight: 0.0,
	heave: 0.0,
	shift: 0.0,
	transfer: 1.0,
	nod: 0.0,
	neck: 0.0,
	ears: 0.0,
	lurch: 0.0,
	jointed: 0.0,
	flippers: false,
	wings: false,
};

/// One limb on its pivot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limb {
	/// The pivot's name in the model.
	pub part: &'static str,
	pub kind: LimbKind,
	/// Where in the stride it is when the stride is at its start: 0, or a
	/// half for the limbs that step between them.
	pub phase: f64,
	/// From the pivot to the sole, in the model's own units.
	pub length: f64,
	/// 1 for a limb on the creature's left (the model's +x), −1 on its
	/// right.
	pub side: f64,
}

/// How a creature is put together, as far as walking goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
	pub limbs: &'static [Limb],
	/// The leg a stride is measured by, pivot to sole, in model units.
	pub leg: f64,
	/// The pivot the head turns on.
	pub head: &'static str,
	/// The pivot a long neck tips on, when it has one: the head then only
	/// turns.
	pub neck: Option<&'static str>,
	/// How it carries its weight.
	pub motion: Motion,
	/// Whether it stands on two legs, which come up in front of it in a
	/// leap, rather than four, which fold under it.
	pub upright: bool,
	/// How it braces a near foot on a measured wall, or `None` for a body
	/// that has no foot to put on one.
	pub brace: Option<Brace>,
}

/// What putting a near foot on a wall asks of a creature's own shape.
///
/// The numbers are the model's, not the rules': the joint the limb turns
/// on and the front of its sole, both in the model's own frame with +x the
/// creature's left and +z the way it faces. The gameplay rule is the
/// rules': a foot's radius out from the face, a hip's height up it, while
/// the body runs at it and braces. The view only decides how the body in
/// the print answers that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brace {
	/// How far the body pitches into the face at a full brace, in radians.
	pub lean: f64,
	/// How far the head lifts against that lean, in radians.
	pub head: f64,
	/// The planted fore limb's pivot, on the creature's left.
	pub hip: [f64; 3],
	/// The front of that limb's sole at rest, on the creature's left.
	pub toe: [f64; 3],
}

impl Brace {
	/// This brace seen from the creature's `side`, which mirrors the
	/// model's x.
	fn on_side(self, side: f64) -> Self {
		Self {
			hip: [self.hip[0] * side, self.hip[1], self.hip[2]],
			toe: [self.toe[0] * side, self.toe[1], self.toe[2]],
			..self
		}
	}
}

/// The most limbs any creature has.
pub const MAX_LIMBS: usize = 4;

const fn limb(part: &'static str, kind: LimbKind, phase: f64, length: f64, side: f64) -> Limb {
	Limb {
		part,
		kind,
		phase,
		length,
		side,
	}
}

/// An ape knuckle-walks on a diagonal trot: each forelimb steps with the
/// hind leg across from it. It is the heaviest body of the five: its weight
/// goes down on the knuckles, the shoulders answer the roll a little, and
/// its head follows the drop a few frames late.
const APE: Build = Build {
	limbs: &[
		limb("leg_fl", LimbKind::Fore, 0.0, 0.66, 1.0),
		limb("leg_br", LimbKind::Hind, 0.0, 0.42, -1.0),
		limb("leg_fr", LimbKind::Fore, 0.5, 0.66, -1.0),
		limb("leg_bl", LimbKind::Hind, 0.5, 0.42, 1.0),
	],
	leg: 0.42,
	head: "head",
	neck: None,
	motion: Motion {
		weight: 0.065,
		heave: 0.008,
		shift: 0.055,
		transfer: 2.0,
		nod: 0.13,
		neck: 0.0,
		ears: 0.0,
		lurch: 0.06,
		jointed: 0.0,
		flippers: false,
		wings: false,
	},
	upright: false,
	// The knuckles reach a long way forward of the shoulder, and the
	// chest is already close to the face at the standoff the rules keep, so
	// the ape leans in the least of the four and hangs its weight down
	// through the planted forearm.
	brace: Some(Brace {
		lean: 0.03,
		head: 0.04,
		hip: [0.3, 0.16, 0.05],
		toe: [0.375, -0.545, 0.39],
	}),
};

/// A llama is mostly neck. Its legs trot softly while the neck and the ears
/// trail the body and catch up a beat later.
const LLAMA: Build = Build {
	limbs: &[
		limb("leg_fl", LimbKind::Fore, 0.0, 0.52, 1.0),
		limb("leg_br", LimbKind::Hind, 0.0, 0.52, -1.0),
		limb("leg_fr", LimbKind::Fore, 0.5, 0.52, -1.0),
		limb("leg_bl", LimbKind::Hind, 0.5, 0.52, 1.0),
	],
	leg: 0.52,
	head: "head",
	neck: Some("neck"),
	motion: Motion {
		weight: 0.025,
		heave: 0.02,
		shift: 0.03,
		transfer: 2.5,
		nod: 0.0,
		neck: 0.09,
		ears: 0.16,
		lurch: 0.03,
		jointed: 0.0,
		flippers: false,
		wings: false,
	},
	upright: false,
	// A llama's chest is the closest thing it has to the wall, so it leans
	// only a little; the neck and ears trail the body as they always do,
	// and the head stays up to watch its landing.
	brace: Some(Brace {
		lean: 0.05,
		head: 0.07,
		hip: [0.115, -0.2, 0.18],
		toe: [0.115, -0.716, 0.278],
	}),
};

/// A penguin's legs are stubs: it waddles, rolling onto each foot and
/// heaving over it, and its flippers answer the roll as a counterbalance.
const PENGUIN: Build = Build {
	limbs: &[
		limb("leg_l", LimbKind::Fore, 0.0, 0.15, 1.0),
		limb("leg_r", LimbKind::Fore, 0.5, 0.15, -1.0),
		limb("arm_l", LimbKind::Arm, 0.5, 0.26, 1.0),
		limb("arm_r", LimbKind::Arm, 0.0, 0.26, -1.0),
	],
	leg: 0.15,
	head: "head",
	neck: None,
	motion: Motion {
		weight: 0.015,
		heave: 0.05,
		shift: 0.13,
		transfer: 2.6,
		nod: 0.025,
		neck: 0.0,
		ears: 0.0,
		lurch: 0.02,
		jointed: 0.0,
		flippers: true,
		wings: false,
	},
	upright: true,
	// A penguin's legs are stubby, so it hauls its whole barrel in at the
	// face and stands tall on the one foot, its flippers out for balance
	// and its bill up out of the wall.
	brace: Some(Brace {
		lean: 0.22,
		head: 0.18,
		hip: [0.115, -0.3, 0.0],
		toe: [0.115, -0.45, 0.194],
	}),
};

/// A robot is jointed: each step is a brace, a short drop and a settle, not
/// a sway. Its weight locks onto the planted side and its arms move in
/// held steps.
const ROBOT: Build = Build {
	limbs: &[
		limb("leg_l", LimbKind::Fore, 0.0, 0.33, 1.0),
		limb("leg_r", LimbKind::Fore, 0.5, 0.33, -1.0),
		limb("arm_l", LimbKind::Arm, 0.5, 0.4, 1.0),
		limb("arm_r", LimbKind::Arm, 0.0, 0.4, -1.0),
	],
	leg: 0.33,
	head: "head",
	neck: None,
	motion: Motion {
		weight: 0.05,
		heave: 0.004,
		shift: 0.018,
		transfer: 5.0,
		nod: 0.02,
		neck: 0.0,
		ears: 0.0,
		lurch: 0.03,
		jointed: 1.0,
		flippers: false,
		wings: false,
	},
	upright: true,
	// A jointed body does not sprawl: it steps its near piston up the face,
	// holds it locked while the body rises, and pushes off square.
	brace: Some(Brace {
		lean: 0.12,
		head: 0.1,
		hip: [0.105, -0.235, 0.0],
		toe: [0.105, -0.56, 0.178],
	}),
};

/// A bird flies: it has a head to look with, no legs to walk on, and a wing
/// stroke that carries the body.
const BIRD: Build = Build {
	limbs: &[],
	leg: 0.2,
	head: "head",
	neck: None,
	motion: Motion {
		wings: true,
		..STILL
	},
	upright: false,
	brace: None,
};

/// How `vessel` is put together, or nothing for a stack of relics.
pub const fn build(vessel: Vessel) -> Option<&'static Build> {
	match vessel {
		Vessel::Ape => Some(&APE),
		Vessel::Llama => Some(&LLAMA),
		Vessel::Penguin => Some(&PENGUIN),
		Vessel::Robot => Some(&ROBOT),
		Vessel::Bird => Some(&BIRD),
		Vessel::ReliquaryStack => None,
	}
}

/// How the body is held at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carriage {
	/// The body's height against its rest: under 1 squashes it, over 1
	/// stretches it. Its width goes the other way, so its volume holds.
	pub squash: f64,
	/// How far the body tips forward, nose down, in radians.
	pub pitch: f64,
	/// How far it rolls onto its left side, in radians.
	pub roll: f64,
	/// How far it rises over its feet, as a share of its half height.
	pub bob: f64,
	/// Each limb of the [`Build`], in its order: its swing about the
	/// model's x (positive takes a hanging foot back) and its spread about
	/// the model's z (positive lifts it away from the body on its side).
	pub limbs: [(f64, f64); MAX_LIMBS],
	/// The head's turn to the creature's right and its tip down, in
	/// radians.
	pub look: (f64, f64),
	/// The head's nod beyond its gaze, in radians: the weight of a heavy
	/// step arriving a few frames after the body.
	pub head_nod: f64,
	/// A long neck's bend beyond its gaze, in radians: the body moves, the
	/// neck follows, and the head follows the neck.
	pub neck_lag: f64,
	/// The ears' tip beyond the head, in radians: they trail it and catch
	/// up.
	pub ears: f64,
}

impl Carriage {
	/// Standing still, at rest.
	pub const REST: Self = Self {
		squash: 1.0,
		pitch: 0.0,
		roll: 0.0,
		bob: 0.0,
		limbs: [(0.0, 0.0); MAX_LIMBS],
		look: (0.0, 0.0),
		head_nod: 0.0,
		neck_lag: 0.0,
		ears: 0.0,
	};
}

impl Default for Carriage {
	fn default() -> Self {
		Self::REST
	}
}

/// The measured wall a husk's foot is on, as the view draws it: the side
/// the near foot is on, how far through the brace it is, and the lean and
/// head lift that go with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallPlant {
	/// 1 for the foot on the creature's left, −1 for the one on its right.
	pub side: f64,
	/// How much of the brace is on: 0 while the body braces with its foot
	/// still under it, 1 when the foot is planted and loaded.
	pub weight: f64,
	/// The body's pitch into the face, in radians.
	pub lean: f64,
	/// The head's lift against that lean, in radians.
	pub head: f64,
	/// The planted limb's slot in its [`Build`].
	pub limb: usize,
}

/// How far through a brace the near foot starts reaching for the face,
/// from 0 (the body braced, its foot still under it) to 1.
const PLANT_LATE: f64 = 0.35;
/// How far a biped tucks its free leg under it while the other is planted,
/// in radians.
const FREE_LEG_TUCK: f64 = 0.18;
/// How deep the body tucks at the moment it braces, before the foot takes
/// the wall.
const PLANT_TUCK: f64 = 0.05;
/// How far the sole is kept out from the measured face, in metres: enough
/// that the body's lean and easing never carry it into the wall.
const PLANT_CLEARANCE: f64 = 0.01;
/// How far the near foot is tucked under the body before it reaches the
/// face, in radians.
const FREE_REACH: f64 = 0.32;

/// How many strides a body takes for every leg length of ground, at its
/// slowest: a stride is this many leg lengths long.
const STRIDE_LEGS: f64 = 1.8;
/// The longest a planted foot reaches either side of the hip, as a share
/// of the leg: about 37°. A faster gait than this allows takes quicker
/// steps rather than longer ones.
const REACH: f64 = 0.6;
/// The quickest a stride cycles, in cycles a second. A slow display tells
/// the rig where it is only thirty times a second, and a quicker cycle
/// would flicker there; a body going faster lets its feet slip rather than
/// blur.
const MOST_CADENCE: f64 = 4.0;
/// Slower than this, in metres a second, a body is standing.
const STILL_SPEED: f64 = 0.04;
/// How quickly a stride fades in and settles out, per second.
const SETTLE_RATE: f64 = 7.0;
/// How quickly the head follows what it looks at: the frequency of a
/// critically damped spring, so it turns, slows and settles on a thing with
/// no snap at the start of a turn and no wobble at its end.
const GAZE_FREQUENCY: f64 = 2.2;
/// The farthest the head turns, and tips up and down, in radians.
const GAZE_TURN: f64 = 1.1;
const GAZE_UP: f64 = 0.45;
const GAZE_DOWN: f64 = 0.85;
/// How far a perched husk looks down past the edge, in radians.
const PERCH_LOOK: f64 = 0.55;
/// How far a landed body eases its settle into the recovery, and how hard
/// the spring of an off-grid landing kicks, between these two by how far it
/// fell.
const LAND_SQUASH_LEAST: f64 = 0.10;
const LAND_SQUASH_MOST: f64 = 0.15;
/// A fall this long, in metres, lands with the deepest squash.
const DEEP_FALL: f64 = 0.9;
/// How hard a landing braces its limbs, in radians, and how much of that a
/// step down keeps against the deepest fall.
const LAND_BRACE: f64 = 0.34;
const LAND_LIMPEST: f64 = 0.6;
/// How far into the landing the hind limbs follow the fore limbs: a beat at
/// a step down, longer as the fall gets heavier.
const LAND_HIND_DELAY: f64 = 0.08;
const LAND_HIND_MOST: f64 = 0.18;
/// How quickly a landing limb takes its weight, and how long a jointed body
/// holds its brace before it eases.
const LAND_PRESS: f64 = 0.12;
const LAND_HOLD: f64 = 0.32;
/// A take-off stretches the body this far, easing back over the first
/// share of the flight.
const TAKE_OFF_STRETCH: f64 = 0.08;
const STRETCH_SHARE: f64 = 0.18;
/// The legs are tucked this far through the flight, held at the extreme,
/// and reach for the landing over the last share.
const TUCK_SHARE: f64 = 0.22;
const TUCK_HELD: f64 = 0.52;
const REACH_SHARE: f64 = 0.42;
/// The frequencies the secondary motion follows at: the head after a heavy
/// step, a long neck after the body, the head after the neck, and the ears
/// after the head. Lower is later.
const NOD_FREQUENCY: f64 = 2.8;
const NECK_FREQUENCY: f64 = 1.7;
const HEAD_FREQUENCY: f64 = 1.3;
const EAR_FREQUENCY: f64 = 1.0;
/// A move longer than this between two frames is the husk set down
/// somewhere new, not a step.
const TELEPORT: f64 = 0.5;
/// Left where it is for longer than this, in seconds, by rules that move it
/// sixty times a second, a body is standing.
const STILL_AFTER: f64 = 0.05;
/// How the body springs back from a leap the rules give no warning of: the
/// spring's frequency, and the kick of a take-off (a stretch) and of the
/// deepest landing (a squash). Each peaks at about a sixth of a second at
/// [`TAKE_OFF_STRETCH`] and [`LAND_SQUASH_MOST`].
const BOUNCE_FREQUENCY: f64 = 3.0;
/// How long the body blends out of how it was held when its state changes
/// (a crouch into a leap, a leap into a landing), in seconds.
const CHANGE_BLEND: f64 = 0.12;
/// How many numbers a carriage holds besides its gaze, which follows on a
/// spring of its own.
const CHANNELS: usize = 7 + 2 * MAX_LIMBS;

/// A smooth step from 0 to 1.
pub(crate) fn smooth(t: f64) -> f64 {
	let t = t.clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

/// Moves `value` towards `target` at `rate` a second, over `delta`.
fn approach(value: &mut f64, target: f64, rate: f64, delta: f64) {
	*value += (target - *value) * (1.0 - (-rate * delta).exp());
}

/// Where a foot is along the ground in its stride at `phase` (wrapped to
/// 0..1), from 1 (as far forward as it goes) to −1: planted and pushed back
/// at an even pace for the first half, then swung forward again.
///
/// The swing leaves the ground at the pace the foot was pushed back at and
/// comes down at the pace it will be pushed back at, so the foot never stops
/// dead: it follows through a little behind where it lifts, sweeps forward,
/// and reaches a little past where it plants before it settles back onto
/// it. A Hermite curve from −1 to 1 whose slopes at both ends match the
/// planted foot's.
///
/// For a player who asked for less motion (`lively` false) the swing does
/// not follow through: it eases from where the foot lifts to where it
/// plants and no further.
pub fn foot_reach(phase: f64, lively: bool) -> f64 {
	let phase = phase.rem_euclid(1.0);
	if phase < 0.5 {
		1.0 - 4.0 * phase
	} else if lively {
		let swung = (phase - 0.5) * 2.0;
		((-8.0 * swung + 12.0) * swung - 2.0) * swung - 1.0
	} else {
		-1.0 + 2.0 * smooth((phase - 0.5) * 2.0)
	}
}

/// Where a jointed foot is in its stride at `phase`: planted at the pace the
/// body covers ground, then lifted, held a moment, moved, and set down with
/// a hold before it takes weight again. It is `foot_reach` without the
/// organic follow-through: a robot does not swing past its mark.
fn jointed_reach(phase: f64) -> f64 {
	let phase = phase.rem_euclid(1.0);
	if phase < 0.5 {
		1.0 - 4.0 * phase
	} else {
		let swung = (phase - 0.5) * 2.0;
		let moved = ((swung - 0.08) / 0.84).clamp(0.0, 1.0);
		-1.0 + 2.0 * smooth(moved)
	}
}

/// A jointed arm's swing at `phase`: it holds near each end of its travel
/// and moves quickly between them, where an organic arm eases through the
/// whole arc.
fn held_swing(phase: f64) -> f64 {
	-0.35 * (2.5 * (TAU * phase.rem_euclid(1.0)).cos()).tanh()
}

/// How much of a step's weight is going down at `phase`, from 1 at a contact
/// to 0 halfway to the next. A jointed body holds its landing a moment; an
/// organic one rocks through it.
fn weight_dip(phase: f64, jointed: f64) -> f64 {
	let step = (phase * 2.0).rem_euclid(1.0);
	let contact = 2.0 * step.min(1.0 - step);
	if jointed > 0.5 {
		const HOLD: f64 = 0.16;
		const RELEASE: f64 = 0.5;
		if contact < HOLD {
			1.0
		} else {
			1.0 - smooth((contact - HOLD) / (RELEASE - HOLD))
		}
	} else {
		(0.5 + 0.5 * (TAU * step).cos()).powf(1.7)
	}
}

/// How far the body has risen over the planted foot at `phase`, from 0 at a
/// contact to 1 between steps.
fn weight_heave(phase: f64) -> f64 {
	(0.5 - 0.5 * (2.0 * TAU * phase).cos()).powf(1.3)
}

/// One husk's walk, kept from frame to frame.
#[derive(Clone, Debug)]
pub struct Footwork {
	build: Option<&'static Build>,
	/// How far through its stride the body is, in strides.
	phase: f64,
	/// How much the body is walking, from 0 (standing) to 1.
	stride: f64,
	/// Where the rules last put the body, and which way it faced.
	last: Option<(Vec3, f64)>,
	/// How long the rules have left it where it is, in seconds: a display
	/// drawing faster than they move it sees it still between their ticks.
	unmoved: f64,
	/// How fast the body went and rose the last time the rules moved it, in
	/// metres a second.
	speed: f64,
	rising: f64,
	/// The highest the body rose in the leap under way, and how far the
	/// last leap fell.
	apex: f64,
	fall: f64,
	/// The head's turn and tip, as they follow what it looks at.
	look: [Spring; 2],
	/// The heavy head's nod after a contact, a long neck's bend after the
	/// body, the head's answer to the neck, and the ears after the head.
	nod: Spring,
	neck: Spring,
	head: Spring,
	ears: Spring,
	/// The state of its walk on the grid, and whether it is in a leap: a
	/// change of either can change how it is held at once.
	act: Option<(Option<HuskMotionState>, bool)>,
	/// The carriage last shown, and how fast each of its numbers moved.
	shown: Option<([f64; CHANNELS], [f64; CHANNELS])>,
	/// What a change left to blend out of: how far the carriage before it
	/// was from the new one, how fast that was changing, and how long ago
	/// the change came, in seconds.
	change: Option<([f64; CHANNELS], [f64; CHANNELS], f64)>,
	/// The stretch of a take-off and the squash of a landing for a leap
	/// off the room's grid, as a share of its height, on a spring.
	bounce: Spring,
	/// Whether what is only for liveliness moves: off for a player who
	/// asked for less motion.
	lively: bool,
	/// Whether a leap off the grid may spring the body about its feet: off
	/// while its seals must stay where the rules put them.
	bouncy: bool,
	/// The side the near foot is planted on while the rules hold a wall
	/// for it, kept from the moment it starts reaching until the push-off
	/// so the foot never swaps mid-brace.
	planted: Option<f64>,
	/// The wall being braced on this frame, as the view draws it.
	wall: Option<WallPlant>,
}

impl Footwork {
	/// A body of `vessel`, standing.
	pub fn new(vessel: Vessel) -> Self {
		Self {
			build: build(vessel),
			phase: 0.0,
			stride: 0.0,
			last: None,
			unmoved: 0.0,
			speed: 0.0,
			rising: 0.0,
			apex: f64::NEG_INFINITY,
			fall: 0.0,
			look: [Spring::new(GAZE_FREQUENCY, 0.0); 2],
			nod: Spring::new(NOD_FREQUENCY, 0.0),
			neck: Spring::new(NECK_FREQUENCY, 0.0),
			head: Spring::new(HEAD_FREQUENCY, 0.0),
			ears: Spring::new(EAR_FREQUENCY, 0.0),
			act: None,
			shown: None,
			change: None,
			bounce: Spring::new(BOUNCE_FREQUENCY, 0.0),
			lively: true,
			bouncy: true,
			planted: None,
			wall: None,
		}
	}

	/// Lets what is only for liveliness move, or holds it still for a
	/// player who asked for less motion.
	pub fn set_lively(&mut self, lively: bool) {
		self.lively = lively;
	}

	/// Lets a leap off the room's grid stretch and squash the body, or
	/// holds it at the size the rules give it: a husk whose ward holds
	/// carries its seals where the rules put them, and a squash about its
	/// feet would carry them off.
	pub fn set_bouncy(&mut self, bouncy: bool) {
		self.bouncy = bouncy;
	}

	/// How the creature is built, if it walks at all.
	pub const fn build(&self) -> Option<&'static Build> {
		self.build
	}

	/// How far through its stride the body is, in strides.
	pub const fn phase(&self) -> f64 {
		self.phase
	}

	/// How long one stride is, in metres, for a body at `pose` going at
	/// `speed` metres a second.
	pub fn stride_length(&self, pose: &HuskPose, speed: f64) -> f64 {
		let leg = self.build.map_or(0.0, |build| build.leg) * pose.scale;
		(STRIDE_LEGS * leg).max(speed / MOST_CADENCE)
	}

	/// Moves on by `delta` seconds with the husk at `pose`, and says how
	/// the body is held.
	pub fn step(&mut self, pose: &HuskPose, delta: f64) -> Carriage {
		let Some(build) = self.build else {
			return Carriage::REST;
		};
		let delta = delta.max(0.0);
		let covered = self.travel(pose, delta);
		let speed = self.speed;
		let state = pose.locomotion.map(|locomotion| locomotion.state);
		let airborne =
			matches!(state, Some(HuskMotionState::Air)) || pose.leaping && state.is_none();
		let stride_length = self.stride_length(pose, speed);
		if stride_length > 0.0 && !airborne {
			self.phase = (self.phase + covered / stride_length).rem_euclid(1.0);
		}
		approach(
			&mut self.stride,
			f64::from(u8::from(speed > STILL_SPEED && !airborne)),
			SETTLE_RATE,
			delta,
		);
		self.wall = self.face(build, pose);
		let mut carriage = self.walk(build, pose, stride_length, delta);
		if let Some(locomotion) = pose.locomotion {
			self.act(
				build,
				pose,
				locomotion.state,
				locomotion.state_fraction,
				&mut carriage,
			);
		} else {
			if pose.leaping {
				tuck(build, 1.0, 0.0, &mut carriage);
			}
			self.spring_off(pose, delta, &mut carriage);
		}
		self.braced(build, pose, &mut carriage);
		self.blend(state, pose.leaping, delta, &mut carriage);
		let target = Self::gaze(pose);
		carriage.look = (
			self.look[0].step(target.0, delta),
			self.look[1].step(target.1, delta),
		);
		carriage
	}

	/// The wall the rules hold the body against this frame, if any: which
	/// side the near foot goes on, how far through the brace it is, and
	/// how far the body leans in.
	fn face(&mut self, build: &Build, pose: &HuskPose) -> Option<WallPlant> {
		let Some(wall) = pose.wall else {
			self.planted = None;
			return None;
		};
		let brace = build.brace?;
		let locomotion = pose.locomotion?;
		if locomotion.state != HuskMotionState::Crouch {
			return None;
		}
		let fraction = locomotion.state_fraction.clamp(0.0, 1.0);
		// The foot is not on the face the moment the body stops at it: the
		// body braces, and over the last of the brace the near foot
		// reaches out and takes the wall as the body rises onto it.
		let weight = smooth((fraction - PLANT_LATE) / (1.0 - PLANT_LATE));
		let side = self.side(build, pose, wall.point);
		let lean = brace.lean * (0.6 + 0.4 * weight);
		let head = brace.head * (0.6 + 0.4 * weight);
		let limb = build
			.limbs
			.iter()
			.position(|limb| limb.kind == LimbKind::Fore && limb.side * side > 0.0)?;
		Some(WallPlant {
			side,
			weight,
			lean,
			head,
			limb,
		})
	}

	/// The side the near foot is on: the foot of the measured face's side
	/// where the face is off the body's middle, and otherwise the foot
	/// that is next to set down. Kept for as long as the wall is.
	fn side(&mut self, build: &Build, pose: &HuskPose, point: Vec3) -> f64 {
		if let Some(side) = self.planted {
			return side;
		}
		let lateral = (point - pose.position).dot(pose.left()) / pose.scale.max(1e-6);
		let side = if lateral.abs() > 0.01 {
			lateral.signum()
		} else {
			// Square at the face, both feet are a hip's width from the
			// contact: the one already swinging forward takes it.
			let mut best = (1.0, f64::NEG_INFINITY);
			for limb in build
				.limbs
				.iter()
				.filter(|limb| limb.kind == LimbKind::Fore)
			{
				let phase = (self.phase + limb.phase).rem_euclid(1.0);
				if phase > best.1 {
					best = (limb.side, phase);
				}
			}
			best.0
		};
		self.planted = Some(side);
		side
	}

	/// Puts the measured face on the near limb and the body: the torso
	/// leans and tucks in, the planted foot reaches out to the face as the
	/// body rises onto it, and the head lifts to keep the bill out of it.
	fn braced(&mut self, build: &Build, pose: &HuskPose, carriage: &mut Carriage) {
		let (Some(plant), Some(wall)) = (self.wall, pose.wall) else {
			return;
		};
		let Some(brace) = build.brace.map(|brace| brace.on_side(plant.side)) else {
			return;
		};
		carriage.pitch += plant.lean;
		carriage.head_nod -= plant.head;
		carriage.squash *= 1.0 - PLANT_TUCK * (1.0 - plant.weight);
		let feet = pose.vessel.half_height();
		let face = wall.point + wall.normal * PLANT_CLEARANCE;
		let contact = Self::in_body(pose, face);
		let swing = aim(brace.hip, brace.toe, contact, carriage.pitch, feet);
		let shown = FREE_REACH + (swing - FREE_REACH) * plant.weight;
		carriage.limbs[plant.limb] = (shown, carriage.limbs[plant.limb].1 * (1.0 - plant.weight));
		if build.upright {
			// A biped stands on the one foot and puts its free leg under it;
			// a penguin's flippers and a robot's arms come out to balance.
			let balance = if build.motion.flippers { 0.25 } else { 0.1 };
			for (slot, limb) in build.limbs.iter().enumerate() {
				match limb.kind {
					LimbKind::Fore if slot != plant.limb => {
						carriage.limbs[slot].0 += FREE_LEG_TUCK * plant.weight;
					}
					LimbKind::Arm => {
						carriage.limbs[slot].1 += limb.side * balance * plant.weight;
					}
					LimbKind::Fore | LimbKind::Hind => {}
				}
			}
		}
	}

	/// A point in the body's own frame, in model units: +x its left, +y up,
	/// +z the way it faces.
	fn in_body(pose: &HuskPose, point: Vec3) -> Vec3 {
		let offset = point - pose.position;
		let scale = pose.scale.max(1e-6);
		Vec3::new(
			offset.dot(pose.left()) / scale,
			offset.y / scale,
			offset.dot(pose.forward()) / scale,
		)
	}

	/// The wall the last frame braced on, while the near foot is reaching
	/// it: the side the brace is on, its weight, and the lean and head lift
	/// it asked of the body.
	pub fn wall_plant(&self) -> Option<WallPlant> {
		self.wall.filter(|plant| plant.weight > 0.0)
	}

	/// Off the room's grid the rules leap a husk with no crouch before it:
	/// the body stretches as it takes off and squashes as it lands, by how
	/// far it fell, on a spring around where the rules hold it.
	fn spring_off(&mut self, pose: &HuskPose, delta: f64, carriage: &mut Carriage) {
		let was_leaping = self.act.is_some_and(|(_, leaping)| leaping);
		if pose.leaping {
			self.apex = self.apex.max(pose.position.y);
		}
		if !self.lively || !self.bouncy {
			self.bounce.settle(0.0);
			if !pose.leaping {
				self.apex = f64::NEG_INFINITY;
			}
			return;
		}
		carriage.squash *= 1.0 + self.bounce.step(0.0, delta);
		// The take-off or the landing is seen as this frame ends: its kick
		// starts from here, whatever the frame rate. A kick of speed v rises
		// to v/(ωe) on a critically damped spring.
		let peak = |share: f64| share * TAU * BOUNCE_FREQUENCY * std::f64::consts::E;
		if self.act.is_some() {
			if pose.leaping && !was_leaping {
				self.bounce.velocity += peak(TAKE_OFF_STRETCH);
			} else if !pose.leaping && was_leaping && self.apex.is_finite() {
				self.fall = (self.apex - pose.position.y).max(0.0);
				self.bounce.velocity -= peak(landing_squash(self.fall));
			}
		}
		if !pose.leaping {
			self.apex = f64::NEG_INFINITY;
		}
	}

	/// Carries `carriage` on from the one shown before when the body's state
	/// changed, so a crouch, a take-off or a landing that changes how it is
	/// held at once is not a cut: the difference, and the speed it was
	/// changing at, die away over [`CHANGE_BLEND`].
	fn blend(
		&mut self,
		state: Option<HuskMotionState>,
		leaping: bool,
		delta: f64,
		carriage: &mut Carriage,
	) {
		let act = (state, leaping);
		let raw = channels(carriage);
		if self.act.is_some_and(|before| before != act)
			&& let Some((shown, speed)) = self.shown
		{
			let offset = std::array::from_fn(|slot| shown[slot] - raw[slot]);
			self.change = Some((offset, speed, 0.0));
		}
		self.act = Some(act);
		let mut blended = raw;
		if let Some((offset, speed, since)) = &mut self.change {
			*since += delta;
			if *since >= CHANGE_BLEND {
				self.change = None;
			} else {
				for (slot, value) in blended.iter_mut().enumerate() {
					*value += f64::from(inertia(
						offset[slot] as f32,
						speed[slot] as f32,
						CHANGE_BLEND as f32,
						*since as f32,
					));
				}
			}
		}
		let speed = match self.shown {
			Some((shown, _)) if delta > 0.0 => {
				std::array::from_fn(|slot| (blended[slot] - shown[slot]) / delta)
			}
			Some((_, speed)) => speed,
			None => [0.0; CHANNELS],
		};
		self.shown = Some((blended, speed));
		set_channels(carriage, blended);
	}

	/// How far the body covered over the ground since last frame, counting
	/// a turn on the spot as the steps it takes, and how fast it went and
	/// rose over the time the rules took to move it. Between the rules' ticks
	/// the body is not standing still, only not yet moved again: its speed is
	/// held until it has been left where it is for longer than a tick or two.
	fn travel(&mut self, pose: &HuskPose, delta: f64) -> f64 {
		let now = (pose.position, pose.heading);
		let Some((was, heading)) = self.last.replace(now) else {
			return 0.0;
		};
		if now == (was, heading) {
			self.unmoved += delta;
			if self.unmoved > STILL_AFTER {
				self.speed = 0.0;
				self.rising = 0.0;
			}
			return 0.0;
		}
		let span = self.unmoved + delta;
		self.unmoved = 0.0;
		let moved = pose.position - was;
		let flat = moved.x.hypot(moved.z);
		if flat > TELEPORT {
			self.speed = 0.0;
			self.rising = 0.0;
			return 0.0;
		}
		let turned = reapers_rules::wrap_angle(pose.heading - heading).abs() * pose.half_width();
		let covered = flat + 0.5 * turned;
		if span > 0.0 {
			self.speed = covered / span;
			self.rising = moved.y / span;
		}
		covered
	}

	/// The legs in step with the ground, the weight of each step, the roll
	/// onto the planted side, the lurch, and the secondary motion that
	/// follows the body late: a heavy head, a long neck, ears.
	fn walk(&mut self, build: &Build, pose: &HuskPose, stride_length: f64, delta: f64) -> Carriage {
		let mut carriage = Carriage::REST;
		let stride = self.stride;
		if stride <= 1e-3 {
			// The step has faded out: let the secondary motion settle where
			// it is rather than freezing mid-nod.
			self.nod.step(0.0, delta);
			self.neck.step(0.0, delta);
			self.head.step(0.0, delta);
			self.ears.step(0.0, delta);
			return carriage;
		}
		let motion = build.motion;
		let impact = weight_dip(self.phase, motion.jointed);
		let heave = weight_heave(self.phase);
		// A share of the half height: down as the weight lands, up over the
		// foot it has landed on.
		carriage.bob = (motion.heave * heave - motion.weight * impact) * stride;
		// The weight crosses to the planted side. A jointed body locks onto
		// it; an organic one rolls through.
		carriage.roll = motion.shift * (motion.transfer * (TAU * self.phase).sin()).tanh() * stride;
		carriage.pitch = motion.lurch * impact * stride;
		for (slot, limb) in build.limbs.iter().take(MAX_LIMBS).enumerate() {
			let phase = self.phase + limb.phase;
			match limb.kind {
				LimbKind::Fore | LimbKind::Hind => {
					// A planted foot goes back half a stride while the body
					// goes forward half a stride.
					let leg = limb.length * pose.scale;
					let reach = (0.25 * stride_length).min(REACH * leg);
					let along = if motion.jointed > 0.5 {
						jointed_reach(phase) * reach
					} else {
						foot_reach(phase, self.lively) * reach
					};
					carriage.limbs[slot].0 = -(along / leg).clamp(-1.0, 1.0).asin() * stride;
				}
				LimbKind::Arm => {
					let swing = if motion.jointed > 0.5 {
						held_swing(phase)
					} else {
						-0.35 * (TAU * phase).cos()
					};
					carriage.limbs[slot].0 = swing * stride;
				}
			}
		}
		// The shoulders answer the roll on a four-legged body: the planted
		// forelimb tucks in and the other comes out.
		if !build.upright && !build.limbs.is_empty() {
			let answer = -motion.shift * 0.5 * (TAU * self.phase).sin() * stride;
			for (slot, limb) in build.limbs.iter().take(MAX_LIMBS).enumerate() {
				if limb.kind == LimbKind::Fore {
					carriage.limbs[slot].1 += limb.side * answer;
				}
			}
		}
		// A penguin's flippers are its counterbalance: the one on the side
		// it is not standing on comes out as the body rolls.
		if motion.flippers {
			let planted = (TAU * self.phase).sin();
			for (slot, limb) in build.limbs.iter().take(MAX_LIMBS).enumerate() {
				if limb.kind == LimbKind::Arm {
					let free = (-limb.side * planted).max(0.0);
					carriage.limbs[slot].1 = limb.side * (0.08 + 0.22 * free) * stride;
				}
			}
		}
		if !self.lively {
			self.nod.settle(0.0);
			self.neck.settle(0.0);
			self.head.settle(0.0);
			self.ears.settle(0.0);
			return carriage;
		}
		let contact = motion.nod * impact * stride;
		if build.neck.is_some() {
			// The body, the neck, the head and the ears, each one later.
			carriage.neck_lag = self.neck.step(motion.neck * impact * stride, delta);
			carriage.head_nod = self.head.step(carriage.neck_lag, delta);
			carriage.ears = self.ears.step(carriage.head_nod, delta);
		} else {
			carriage.head_nod = self.nod.step(contact, delta);
		}
		carriage
	}

	/// What each state of a walk on the grid adds: the lean at an edge, the
	/// gathering crouch, the stretch, tuck and reach of a leap, and the
	/// squash of a landing.
	fn act(
		&mut self,
		build: &Build,
		pose: &HuskPose,
		state: HuskMotionState,
		fraction: f64,
		carriage: &mut Carriage,
	) {
		let fraction = fraction.clamp(0.0, 1.0);
		if state == HuskMotionState::Air {
			self.apex = self.apex.max(pose.position.y);
		} else if self.apex.is_finite() {
			// Down: how far it fell decides how hard it lands.
			self.fall = (self.apex - pose.position.y).max(0.0);
			self.apex = f64::NEG_INFINITY;
		}
		match state {
			HuskMotionState::Edge => {
				// It slows to the brink and leans to look over.
				carriage.pitch += 0.12 * smooth(fraction);
			}
			HuskMotionState::Crouch if self.wall.is_some() => {
				// A brace on a measured wall: the wall's own lean and tuck,
				// set by the plant, rather than the gather for a leap off
				// flat ground.
			}
			HuskMotionState::Crouch => {
				// It gathers, and holds the gather for the last of the state:
				// the extreme the print reads before the push. The rules
				// lower its middle over its feet; the rig turns that into
				// contact compression, so nothing is squashed here twice.
				let gather = smooth((fraction / 0.7).min(1.0));
				carriage.pitch += 0.12 * gather;
				brace(build, 0.25 * gather, carriage);
			}
			HuskMotionState::Air => {
				// Push, held tuck, then reach: each a readable silhouette,
				// while the root goes on following the rules' arc every
				// frame.
				let stretch = 1.0 - smooth(fraction / STRETCH_SHARE);
				carriage.squash *= 1.0 + TAKE_OFF_STRETCH * stretch;
				// The nose follows the arc: up as it rises, down as it falls.
				carriage.pitch += (-self.rising / 3.0).atan().clamp(-0.4, 0.4);
				let folded = if fraction < TUCK_SHARE {
					smooth(fraction / TUCK_SHARE)
				} else if fraction < TUCK_HELD {
					1.0
				} else {
					1.0 - smooth((fraction - TUCK_HELD) / 0.18)
				};
				let reaching = smooth((fraction - (1.0 - REACH_SHARE)) / REACH_SHARE);
				tuck(build, folded, reaching, carriage);
			}
			HuskMotionState::Land => {
				// The forefeet take the weight first and the hind feet
				// follow, the delay and depth growing with the fall the
				// rules measured; a jointed body comes down square and
				// holds. The rules' own dip at touchdown is the compression
				// the rig draws on the contact, so no squash is added here.
				landing(build, fraction, self.fall, self.lively, carriage);
			}
			HuskMotionState::Recover => {
				let depth = landing_squash(self.fall);
				carriage.squash *= 1.0 - 0.3 * depth * (1.0 - smooth(fraction));
			}
			HuskMotionState::Idle
			| HuskMotionState::Turn
			| HuskMotionState::Walk
			| HuskMotionState::Run => {}
		}
	}

	/// Where the head would look, as its turn and tip: at where the feet
	/// come down next, and down over the edge of a perch.
	fn gaze(pose: &HuskPose) -> (f64, f64) {
		let target = pose
			.locomotion
			.and_then(|locomotion| locomotion.next_foothold);
		let Some(target) = target else {
			let perched = pose.footing == Footing::Ledge
				&& pose
					.locomotion
					.is_some_and(|locomotion| locomotion.state == HuskMotionState::Idle);
			return (0.0, if perched { PERCH_LOOK } else { 0.0 });
		};
		let eye = pose.position + Vec3::new(0.0, 0.6 * pose.half_height(), 0.0);
		let way = target - eye;
		let (sin, cos) = pose.heading.sin_cos();
		let ahead = way.x * sin + way.z * cos;
		let right = way.x * cos - way.z * sin;
		let flat = ahead.hypot(right);
		if flat < 0.5 * pose.half_width() {
			// Underfoot: look down at it, not round at it.
			return (0.0, GAZE_DOWN);
		}
		(
			right.atan2(ahead).clamp(-GAZE_TURN, GAZE_TURN),
			(-way.y).atan2(flat).clamp(-GAZE_UP, GAZE_DOWN),
		)
	}
}

/// A carriage's numbers besides its gaze, in one order.
fn channels(carriage: &Carriage) -> [f64; CHANNELS] {
	let mut all = [0.0; CHANNELS];
	all[..7].copy_from_slice(&[
		carriage.squash,
		carriage.pitch,
		carriage.roll,
		carriage.bob,
		carriage.head_nod,
		carriage.neck_lag,
		carriage.ears,
	]);
	for (slot, (swing, spread)) in carriage.limbs.iter().enumerate() {
		all[7 + 2 * slot] = *swing;
		all[8 + 2 * slot] = *spread;
	}
	all
}

fn set_channels(carriage: &mut Carriage, all: [f64; CHANNELS]) {
	[carriage.squash, carriage.pitch, carriage.roll, carriage.bob] =
		[all[0], all[1], all[2], all[3]];
	[carriage.head_nod, carriage.neck_lag, carriage.ears] = [all[4], all[5], all[6]];
	for (slot, limb) in carriage.limbs.iter_mut().enumerate() {
		*limb = (all[7 + 2 * slot], all[8 + 2 * slot]);
	}
}

/// How deep a landing from `fall` metres squashes the body.
fn landing_squash(fall: f64) -> f64 {
	LAND_SQUASH_LEAST + (LAND_SQUASH_MOST - LAND_SQUASH_LEAST) * (fall / DEEP_FALL).clamp(0.0, 1.0)
}

/// How much of a landing has reached a limb `delay` into the state: down
/// quickly, then eased as the body rises. A jointed body takes it in one
/// hard step and holds it before it lets go.
fn landing_press(fraction: f64, delay: f64, jointed: f64) -> f64 {
	let since = (fraction - delay).max(0.0);
	if since < LAND_PRESS {
		return smooth(since / LAND_PRESS);
	}
	if jointed > 0.5 {
		if since < LAND_HOLD {
			return 1.0;
		}
		return 1.0 - smooth((since - LAND_HOLD) / (1.0 - LAND_HOLD));
	}
	1.0 - smooth((since - LAND_PRESS) / (1.0 - delay - LAND_PRESS).max(1e-6))
}

/// The legs take a landing, and the body follows through: an organic body
/// puts its forefeet down first, its hind feet a beat later and its arms
/// out, while a jointed one braces square in one hard step and holds. The
/// depth of the brace grows with the fall the rules measured, and a player
/// who asked for less motion sees the brace without the delay.
fn landing(build: &Build, fraction: f64, fall: f64, lively: bool, carriage: &mut Carriage) {
	let motion = build.motion;
	let weight = (fall / DEEP_FALL).clamp(0.0, 1.0);
	let depth = LAND_BRACE * (LAND_LIMPEST + (1.0 - LAND_LIMPEST) * weight);
	if motion.jointed > 0.5 {
		brace(
			build,
			depth * landing_press(fraction, 0.0, motion.jointed),
			carriage,
		);
		return;
	}
	let delay = if lively {
		LAND_HIND_DELAY + (LAND_HIND_MOST - LAND_HIND_DELAY) * weight
	} else {
		0.0
	};
	let fore = landing_press(fraction, 0.0, 0.0);
	let hind = landing_press(fraction, delay, 0.0);
	for (slot, limb) in build.limbs.iter().take(MAX_LIMBS).enumerate() {
		match limb.kind {
			LimbKind::Fore => carriage.limbs[slot].0 -= depth * fore,
			LimbKind::Hind => carriage.limbs[slot].0 += depth * hind,
			LimbKind::Arm => {
				carriage.limbs[slot].1 += limb.side * depth * 1.5 * fore;
			}
		}
	}
	if !lively {
		return;
	}
	// The weight runs on up the body a beat after the forefeet take it: the
	// chest tips, the head nods, and a long neck and the ears trail it.
	let nod = 0.22 * (LAND_LIMPEST + (1.0 - LAND_LIMPEST) * weight);
	carriage.pitch += 0.08 * weight * fore;
	carriage.head_nod += nod * landing_press(fraction, LAND_PRESS, 0.0);
	if build.neck.is_some() {
		carriage.neck_lag += nod * landing_press(fraction, LAND_PRESS + 0.05, 0.0);
		carriage.ears += nod * landing_press(fraction, LAND_PRESS + 0.1, 0.0);
	}
}

/// Legs set wide to push off or take a landing: fore legs forward, hind
/// legs back, arms out.
fn brace(build: &Build, amount: f64, carriage: &mut Carriage) {
	for (slot, limb) in build.limbs.iter().take(MAX_LIMBS).enumerate() {
		match limb.kind {
			LimbKind::Fore => carriage.limbs[slot].0 -= amount,
			LimbKind::Hind => carriage.limbs[slot].0 += amount,
			LimbKind::Arm => carriage.limbs[slot].1 += limb.side * amount * 1.5,
		}
	}
}

/// The legs in the air: folded under the body by `folded`, then reaching
/// for the landing by `reaching`; arms thrown out for balance.
fn tuck(build: &Build, folded: f64, reaching: f64, carriage: &mut Carriage) {
	let held = 1.0 - reaching;
	for (slot, limb) in build.limbs.iter().take(MAX_LIMBS).enumerate() {
		let (swing, spread) = match limb.kind {
			// A biped's legs come up in front of it, then straighten.
			LimbKind::Fore if build.upright => (-0.8 * folded * held - 0.2 * reaching, 0.0),
			LimbKind::Fore => (0.7 * folded * held - 0.6 * reaching, 0.0),
			LimbKind::Hind => (-0.7 * folded * held + 0.3 * reaching, 0.0),
			LimbKind::Arm => {
				(
					-0.3 * folded,
					limb.side * (0.9 * folded * held + 0.5 * reaching),
				)
			}
		};
		carriage.limbs[slot] = (swing, spread);
	}
}

/// Where a sole at `toe` on the limb turning at `hip` ends up after the
/// limb's `swing` about the model's x and `spread` about its z: the same
/// order [`HuskRig`](super::husk::HuskRig) sends them in. Kept for the unit
/// tests that hold the brace's foot against the face.
#[cfg(test)]
fn turned(hip: [f64; 3], toe: [f64; 3], swing: f64, spread: f64) -> Vec3 {
	let (dx, dy, dz) = (toe[0] - hip[0], toe[1] - hip[1], toe[2] - hip[2]);
	// The spread turns the limb about the model's z first, so it moves the
	// toe out to the side; the swing then takes it about x.
	let (spread_sin, spread_cos) = spread.sin_cos();
	let x = dx * spread_cos - dy * spread_sin;
	let y = dx * spread_sin + dy * spread_cos;
	let (swing_sin, swing_cos) = swing.sin_cos();
	Vec3::new(
		hip[0] + x,
		hip[1] + y * swing_cos - dz * swing_sin,
		hip[2] + y * swing_sin + dz * swing_cos,
	)
}

/// Where a model's own point is drawn under the body's lean about its
/// feet, in the model's root frame: the y and z the host draws.
fn swayed(y: f64, z: f64, pitch: f64, feet: f64) -> (f64, f64) {
	let (sin, cos) = pitch.sin_cos();
	let rel_y = y + feet;
	(-feet + rel_y * cos - z * sin, rel_y * sin + z * cos)
}

/// The model's own point that is drawn at the root frame's `y` and `z`
/// under the body's lean about its feet.
fn unswayed(y: f64, z: f64, pitch: f64, feet: f64) -> (f64, f64) {
	let (sin, cos) = pitch.sin_cos();
	let rel_y = y + feet;
	(rel_y * cos + z * sin - feet, -rel_y * sin + z * cos)
}

/// The swing that puts the near sole's front on the face: on the face at
/// the nearest height a hanging limb can reach it, and otherwise pointing
/// straight at the contact, as far out as the limb goes.
fn aim(hip: [f64; 3], toe: [f64; 3], contact: Vec3, pitch: f64, feet: f64) -> f64 {
	let dy = toe[1] - hip[1];
	let dz = toe[2] - hip[2];
	let radius = dy.hypot(dz);
	let (hip_y, hip_z) = swayed(hip[1], hip[2], pitch, feet);
	let across = contact.z - hip_z;
	let (want_y, want_z) = if radius > 0.0 && across.abs() <= radius {
		// The face crosses the sole's own circle: take the lower crossing,
		// because a foot hangs below the joint that swings it.
		(
			hip_y - (radius * radius - across * across).sqrt(),
			contact.z,
		)
	} else {
		// Out of reach: point the sole at the contact and take what the
		// limb has.
		(contact.y, contact.z)
	};
	let (model_y, model_z) = unswayed(want_y, want_z, pitch, feet);
	((model_z - hip[2]).atan2(model_y - hip[1]) - dz.atan2(dy)).clamp(-LIMB_MOST, LIMB_MOST)
}

#[cfg(test)]
mod tests {
	use reapers_rules::HuskLocomotion;

	use super::*;

	const FRAME: f64 = 1.0 / 30.0;

	/// A penguin of the room's size at `position`, facing straight ahead,
	/// doing `state`.
	fn penguin(position: Vec3, state: HuskMotionState, fraction: f64) -> HuskPose {
		HuskPose {
			scale: 0.53,
			ground: Some(-1.45),
			locomotion: Some(HuskLocomotion {
				state,
				state_fraction: fraction,
				support_height: -1.45,
				next_foothold: None,
			}),
			..HuskPose::new(Vessel::Penguin, position, 0.0)
		}
	}

	/// Walks a penguin straight ahead at `speed` for `seconds`, from `z`,
	/// handing each frame's carriage and the distance walked to `frame`.
	fn walk(
		footwork: &mut Footwork,
		speed: f64,
		seconds: f64,
		z: &mut f64,
		mut frame: impl FnMut(&Footwork, &Carriage, f64),
	) {
		let frames = (seconds / FRAME).round() as usize;
		for _ in 0..frames {
			*z += speed * FRAME;
			let pose = penguin(Vec3::new(0.0, -1.2, *z), HuskMotionState::Walk, 0.0);
			let carriage = footwork.step(&pose, FRAME);
			frame(footwork, &carriage, *z);
		}
	}

	#[test]
	fn a_stride_pushes_back_evenly_and_swings_forward() {
		for lively in [true, false] {
			assert!((foot_reach(0.0, lively) - 1.0).abs() < 1e-12);
			assert!(foot_reach(0.25, lively).abs() < 1e-12);
			assert!((foot_reach(0.5, lively) + 1.0).abs() < 1e-12);
			assert!((foot_reach(0.75, lively)).abs() < 1e-12);
			assert!((foot_reach(1.0, lively) - 1.0).abs() < 1e-12);
		}
	}

	#[test]
	fn a_foot_swings_on_at_the_pace_it_was_planted() {
		let step = 1e-6;
		let pace = |phase: f64| {
			(foot_reach(phase + step, true) - foot_reach(phase - step, true)) / (2.0 * step)
		};
		// No stop where it lifts or where it plants: the planted pace, −4
		// strides' reach a stride, carries through both.
		for at in [0.5, 1.0] {
			let before = (foot_reach(at - step, true) - foot_reach(at - 2.0 * step, true)) / step;
			let after = (foot_reach(at + 2.0 * step, true) - foot_reach(at + step, true)) / step;
			assert!(
				(before - after).abs() < 1e-3,
				"at {at}: {before} then {after}"
			);
			assert!((before + 4.0).abs() < 1e-3);
		}
		// It follows through a little past each end, and no further.
		let swing: Vec<f64> = (0..=1000)
			.map(|n| foot_reach(0.5 + 0.0005 * f64::from(n), true))
			.collect();
		let lowest = swing.iter().copied().fold(f64::INFINITY, f64::min);
		let highest = swing.iter().copied().fold(f64::NEG_INFINITY, f64::max);
		assert!(lowest < -1.05 && lowest > -1.1, "{lowest}");
		assert!(highest > 1.05 && highest < 1.1, "{highest}");
		assert!(pace(0.75) > 4.0, "it sweeps forward fast in the middle");
	}

	#[test]
	fn for_less_motion_a_foot_swings_no_further_than_it_plants() {
		let swing: Vec<f64> = (0..=1000)
			.map(|n| foot_reach(0.5 + 0.0005 * f64::from(n), false))
			.collect();
		assert!(swing.iter().all(|reach| (-1.0..=1.0).contains(reach)));
		// And a body walked for a player who asked for less motion swings
		// its legs on that stride, not the one that follows through.
		let walked = |lively: bool| {
			let mut footwork = Footwork::new(Vessel::Penguin);
			footwork.set_lively(lively);
			let mut z = 2.0;
			let mut swings = Vec::new();
			walk(
				&mut footwork,
				Vessel::Penguin.walk_speed(),
				2.0,
				&mut z,
				|_, carriage, _| swings.push(carriage.limbs[0].0),
			);
			swings
		};
		assert_ne!(walked(true), walked(false));
	}

	#[test]
	fn a_planted_foot_does_not_skate() {
		let mut footwork = Footwork::new(Vessel::Penguin);
		let mut z = 2.0;
		let speed = Vessel::Penguin.walk_speed();
		// Long enough for the walk to have faded all the way in.
		walk(&mut footwork, speed, 3.0, &mut z, |_, _, _| {});
		let leg = PENGUIN.limbs[0].length * 0.53;
		let mut planted: Vec<f64> = Vec::new();
		let mut slips = Vec::new();
		walk(
			&mut footwork,
			speed,
			2.0,
			&mut z,
			|footwork, carriage, z| {
				let phase = (footwork.phase() + PENGUIN.limbs[0].phase).rem_euclid(1.0);
				// Where the foot is along the ground: the hip's place, and how
				// far forward of it the swing puts the foot.
				let foot = z - leg * carriage.limbs[0].0.sin();
				if (0.03..0.47).contains(&phase) {
					planted.push(foot);
				} else if !planted.is_empty() {
					let (low, high) = planted
						.iter()
						.fold((f64::MAX, f64::MIN), |(low, high), &at| {
							(low.min(at), high.max(at))
						});
					slips.push(high - low);
					planted.clear();
				}
			},
		);
		assert!(!slips.is_empty(), "the penguin took steps");
		for slip in slips {
			assert!(slip < 0.004, "a planted foot slid {slip} m");
		}
	}

	#[test]
	fn a_body_that_stops_settles_onto_its_feet() {
		let mut footwork = Footwork::new(Vessel::Ape);
		let mut z = 2.0;
		walk(&mut footwork, 0.7, 2.0, &mut z, |_, _, _| {});
		let mut last = Carriage::REST;
		walk(&mut footwork, 0.0, 1.5, &mut z, |_, carriage, _| {
			last = *carriage;
		});
		for (swing, spread) in last.limbs {
			assert!(
				swing.abs() < 0.01 && spread.abs() < 0.01,
				"{swing} {spread}"
			);
		}
		assert!(last.roll.abs() < 0.01);
	}

	#[test]
	fn a_quick_body_takes_quicker_steps_not_impossible_ones() {
		let footwork = Footwork::new(Vessel::Penguin);
		let pose = penguin(Vec3::new(0.0, -1.2, 2.0), HuskMotionState::Run, 0.0);
		let bolt = Vessel::Penguin.bolt_speed();
		let stride = footwork.stride_length(&pose, bolt);
		assert!(bolt / stride <= MOST_CADENCE + 1e-9);
		assert!(footwork.stride_length(&pose, 0.1) > 0.0);
	}

	/// The carriage of a penguin held `fraction` through `state`, once it has
	/// blended into it, after a leap that fell `fall` metres.
	fn holding(state: HuskMotionState, fraction: f64, fall: f64) -> Carriage {
		let mut footwork = Footwork::new(Vessel::Penguin);
		// Up in the air, then down, so it knows how far it fell.
		footwork.step(
			&penguin(Vec3::new(0.0, -1.0 + fall, 2.0), HuskMotionState::Air, 0.5),
			FRAME,
		);
		footwork.step(
			&penguin(Vec3::new(0.0, -1.0, 2.0), HuskMotionState::Land, 0.0),
			FRAME,
		);
		let held = penguin(Vec3::new(0.0, -1.0, 2.0), state, fraction);
		for _ in 0..10 {
			footwork.step(&held, FRAME);
		}
		footwork.step(&held, FRAME)
	}

	#[test]
	fn a_leap_off_the_grid_stretches_on_take_off_and_squashes_on_landing() {
		let off_grid = |height: f64, leaping: bool| {
			HuskPose {
				leaping,
				..HuskPose::new(Vessel::Penguin, Vec3::new(0.0, height, 2.0), 0.0)
			}
		};
		let leap = |lively: bool, rate: f64| {
			let mut footwork = Footwork::new(Vessel::Penguin);
			footwork.set_lively(lively);
			let mut squashes = Vec::new();
			let frames = (1.5 * rate) as usize;
			for frame in 0..frames {
				let t = frame as f64 / rate;
				// Up for half a second, rising half a metre and falling a
				// metre, then down.
				let leaping = (0.2..0.7).contains(&t);
				let height = if leaping {
					let share = (t - 0.2) / 0.5;
					-1.0 + 2.0 * share * (1.0 - share) - 0.5 * share
				} else if t < 0.2 {
					-1.0
				} else {
					-1.5
				};
				squashes.push(footwork.step(&off_grid(height, leaping), 1.0 / rate).squash);
			}
			squashes
		};
		let sixty = leap(true, 60.0);
		let most = sixty.iter().copied().fold(0.0_f64, f64::max);
		let least = sixty.iter().copied().fold(2.0_f64, f64::min);
		assert!(most > 1.0 + 0.6 * TAKE_OFF_STRETCH, "it stretches: {most}");
		assert!(
			least < 1.0 - 0.6 * LAND_SQUASH_LEAST,
			"it squashes: {least}"
		);
		assert!((sixty.last().unwrap() - 1.0).abs() < 1e-3, "and settles");
		// The same at thirty frames a second, but for the frame a take-off
		// or a landing is first seen in, which a slower display sees later.
		let thirty = leap(true, 30.0);
		for (frame, squash) in thirty.iter().enumerate() {
			let t = frame as f64 / 30.0;
			if [0.2, 0.7].iter().any(|at| (t - at).abs() < 0.04) {
				continue;
			}
			assert!(
				(squash - sixty[2 * frame]).abs() < 0.012,
				"{frame}: {squash} {}",
				sixty[2 * frame]
			);
		}
		let fewest = thirty.iter().copied().fold(2.0_f64, f64::min);
		assert!((fewest - least).abs() < 0.015, "{fewest} {least}");
		// Held still for a player who asked for less motion.
		assert!(
			leap(false, 60.0)
				.iter()
				.all(|squash| (*squash - 1.0).abs() < 1e-12)
		);
	}

	#[test]
	fn a_change_of_state_carries_on_how_the_body_was_held() {
		// Reaching for the ground at the end of a leap, then landing: the
		// legs are not snapped from their reach to their brace.
		let mut footwork = Footwork::new(Vessel::Penguin);
		let at = Vec3::new(0.0, -1.0, 2.0);
		let mut reaching = Carriage::REST;
		for fraction in [0.9, 0.95, 0.99] {
			reaching = footwork.step(&penguin(at, HuskMotionState::Air, fraction), FRAME);
		}
		let landed = footwork.step(&penguin(at, HuskMotionState::Land, 0.0), FRAME);
		let mut fresh = Footwork::new(Vessel::Penguin);
		let raw = fresh.step(&penguin(at, HuskMotionState::Land, 0.0), FRAME);
		let jump = (raw.limbs[0].0 - reaching.limbs[0].0).abs();
		assert!(jump > 0.15, "a cut to blend: {jump}");
		// A frame on, it has gone on the way it was going, not jumped.
		let moved = (landed.limbs[0].0 - reaching.limbs[0].0).abs();
		assert!(moved < 0.5 * jump, "{moved} of {jump}");
		// Once the blend is over, the landing is held as it would be anyway.
		let mut later = landed;
		for _ in 0..4 {
			later = footwork.step(&penguin(at, HuskMotionState::Land, 0.0), FRAME);
		}
		for _ in 0..4 {
			fresh.step(&penguin(at, HuskMotionState::Land, 0.0), FRAME);
		}
		let settled = fresh.step(&penguin(at, HuskMotionState::Land, 0.0), FRAME);
		assert!((later.limbs[0].0 - settled.limbs[0].0).abs() < 1e-9);
		assert!((later.squash - settled.squash).abs() < 1e-9);
	}

	#[test]
	fn a_crouch_and_a_landing_leave_their_compression_to_the_pose_and_a_take_off_stretches() {
		// The rules lower the middle of a gathering or landing body below its
		// neutral half height. That lowering is the compression: the gait
		// adds none of its own, or the rig would draw it twice and sink the
		// feet.
		let crouched = holding(HuskMotionState::Crouch, 1.0, 0.0);
		assert!((crouched.squash - 1.0).abs() < 1e-9, "{}", crouched.squash);
		assert!(crouched.pitch > 0.1, "the gather still leans: {crouched:?}");
		let soft = holding(HuskMotionState::Land, 0.25, 0.1).squash;
		let hard = holding(HuskMotionState::Land, 0.25, 1.2).squash;
		assert!((soft - 1.0).abs() < 1e-9 && (hard - 1.0).abs() < 1e-9);
		let off = holding(HuskMotionState::Air, 0.0, 0.0).squash;
		assert!((1.05..=1.1).contains(&off), "{off}");
		let apex = holding(HuskMotionState::Air, 0.5, 0.0).squash;
		assert!((apex - 1.0).abs() < 1e-9);
		let stood = holding(HuskMotionState::Recover, 1.0, 1.2).squash;
		assert!((stood - 1.0).abs() < 1e-9);
	}

	/// A landing of `vessel` from `fall` metres up, at thirty frames a
	/// second: every carriage through the land state, once its blend is
	/// over. The middle dips with the impact, as the rules lower it.
	fn landing_frames(vessel: Vessel, fall: f64, lively: bool) -> Vec<Carriage> {
		let floor = -1.45;
		let profile = vessel.locomotion();
		let scale = profile.body_height / (2.0 * vessel.half_height());
		let centre = floor + profile.half_height();
		let mut footwork = Footwork::new(vessel);
		footwork.set_lively(lively);
		let at = |state, fraction, height| {
			HuskPose {
				leaping: matches!(state, HuskMotionState::Air | HuskMotionState::Land),
				scale,
				ground: Some(floor),
				locomotion: Some(HuskLocomotion {
					state,
					state_fraction: fraction,
					support_height: floor,
					next_foothold: None,
				}),
				..HuskPose::new(vessel, Vec3::new(0.0, height, 2.4), 0.0)
			}
		};
		footwork.step(&at(HuskMotionState::Air, 0.5, centre + fall), FRAME);
		footwork.step(&at(HuskMotionState::Land, 0.0, centre - 0.03), FRAME);
		(0..=40)
			.map(|step| {
				let fraction = f64::from(step) / 40.0;
				footwork.step(&at(HuskMotionState::Land, fraction, centre - 0.03), FRAME)
			})
			.collect()
	}

	/// Where in a landing a limb's press reaches its deepest: the first
	/// frames are still blending out of the flight.
	fn press_peak(press: &[f64]) -> usize {
		press
			.iter()
			.enumerate()
			.skip(6)
			.fold((6, f64::NEG_INFINITY), |best, (at, press)| {
				if *press > best.1 { (at, *press) } else { best }
			})
			.0
	}

	/// The fore limb's press through `carriages`, or nothing for a body with
	/// no fore limb.
	fn fore_press(vessel: Vessel, carriages: &[Carriage]) -> Option<Vec<f64>> {
		let build = build(vessel)?;
		let fore = build
			.limbs
			.iter()
			.position(|limb| limb.kind == LimbKind::Fore)?;
		Some(
			carriages
				.iter()
				.map(|carriage| -carriage.limbs[fore].0)
				.collect(),
		)
	}

	/// The fore and hind presses of `carriages`, or nothing for a body
	/// without a hind leg.
	fn presses(vessel: Vessel, carriages: &[Carriage]) -> Option<(Vec<f64>, Vec<f64>)> {
		let build = build(vessel)?;
		let hind = build
			.limbs
			.iter()
			.position(|limb| limb.kind == LimbKind::Hind)?;
		let fore = fore_press(vessel, carriages)?;
		let hind = carriages
			.iter()
			.map(|carriage| carriage.limbs[hind].0)
			.collect();
		Some((fore, hind))
	}

	#[test]
	fn a_landing_puts_the_forefeet_down_first_and_the_hind_feet_follow() {
		for vessel in [Vessel::Ape, Vessel::Llama] {
			let carriages = landing_frames(vessel, 0.7, true);
			let (fore, hind) = presses(vessel, &carriages).expect("a four-legged body");
			let deepest = fore.iter().copied().fold(0.0_f64, f64::max);
			assert!(deepest > 0.1, "{vessel:?} does not brace: {fore:?}");
			let lag = press_peak(&hind) as i64 - press_peak(&fore) as i64;
			assert!(
				lag >= 2,
				"{vessel:?}: the hind feet land {lag} frames after the forefeet"
			);
		}
	}

	#[test]
	fn a_jointed_landing_braces_square_and_holds() {
		let vessel = Vessel::Robot;
		let carriages = landing_frames(vessel, 0.7, true);
		let build = build(vessel).expect("a robot has a build");
		let legs: Vec<usize> = build
			.limbs
			.iter()
			.enumerate()
			.filter(|(_, limb)| limb.kind == LimbKind::Fore)
			.map(|(slot, _)| slot)
			.collect();
		let fore: Vec<f64> = carriages
			.iter()
			.map(|carriage| -carriage.limbs[legs[0]].0)
			.collect();
		let peak = press_peak(&fore);
		let deepest = fore[peak];
		assert!(deepest > 0.15, "the robot does not brace: {deepest}");
		let held = fore
			.iter()
			.filter(|press| (**press - deepest).abs() < 1e-6)
			.count();
		assert!(held >= 3, "the robot's brace is not held: {held} frames");
		for leg in &legs {
			assert!(
				(carriages[peak].limbs[*leg].0 + deepest).abs() < 1e-6,
				"the robot's legs do not brace together"
			);
		}
	}

	#[test]
	fn a_heavier_fall_braces_deeper() {
		for vessel in [Vessel::Ape, Vessel::Llama, Vessel::Penguin, Vessel::Robot] {
			let light = landing_frames(vessel, 0.05, true);
			let heavy = landing_frames(vessel, 0.9, true);
			let reach = |carriages: &[Carriage]| {
				let fore = fore_press(vessel, carriages).expect("a legged body");
				fore.iter().copied().fold(0.0_f64, f64::max)
			};
			let (light, heavy) = (reach(&light), reach(&heavy));
			assert!(
				heavy > light + 0.03,
				"{vessel:?}: a heavy fall braces {heavy}, a light one {light}"
			);
		}
	}

	#[test]
	fn for_less_motion_a_landing_braces_at_once_without_the_follow_through() {
		let vessel = Vessel::Ape;
		let lively = landing_frames(vessel, 0.7, true);
		let steady = landing_frames(vessel, 0.7, false);
		let (fore, hind) = presses(vessel, &steady).expect("an ape has both");
		for (at, (fore, hind)) in fore.iter().zip(&hind).enumerate().skip(6) {
			assert!(
				(fore - hind).abs() < 1e-9,
				"frame {at}: the forefeet and hind feet do not brace together"
			);
			assert_eq!(steady[at].head_nod, 0.0);
			assert_eq!(steady[at].ears, 0.0);
		}
		let (fore, hind) = presses(vessel, &lively).expect("an ape has both");
		assert!(
			fore.iter()
				.zip(&hind)
				.skip(6)
				.any(|(fore, hind)| (fore - hind).abs() > 0.02),
			"the lively landing has no fore/hind delay"
		);
	}

	#[test]
	fn a_leap_tucks_at_its_height_and_reaches_for_the_landing() {
		let mut footwork = Footwork::new(Vessel::Ape);
		let ape = |fraction| {
			HuskPose {
				locomotion: Some(HuskLocomotion {
					state: HuskMotionState::Air,
					state_fraction: fraction,
					support_height: -1.45,
					next_foothold: None,
				}),
				..HuskPose::new(Vessel::Ape, Vec3::new(0.0, -0.8, 2.5), 0.0)
			}
		};
		let tucked = footwork.step(&ape(0.35), FRAME);
		let reaching = footwork.step(&ape(0.98), FRAME);
		// The fore legs fold back under the body, then reach forward.
		assert!(tucked.limbs[0].0 > 0.4, "{:?}", tucked.limbs);
		assert!(reaching.limbs[0].0 < -0.4, "{:?}", reaching.limbs);
		// The hind legs fold forward under it.
		assert!(tucked.limbs[1].0 < -0.4, "{:?}", tucked.limbs);
	}

	#[test]
	fn the_head_looks_where_the_feet_go_next_and_down_from_a_perch() {
		let look = |foothold: Option<Vec3>, footing: Footing| {
			let mut footwork = Footwork::new(Vessel::Ape);
			let pose = HuskPose {
				footing,
				locomotion: Some(HuskLocomotion {
					state: HuskMotionState::Idle,
					state_fraction: 0.0,
					support_height: -0.6,
					next_foothold: foothold,
				}),
				..HuskPose::new(Vessel::Ape, Vec3::new(0.0, -0.3, 2.5), 0.0)
			};
			let mut carriage = Carriage::REST;
			for _ in 0..60 {
				carriage = footwork.step(&pose, FRAME);
			}
			carriage.look
		};
		// Ahead of it, down and to its right: the floor beyond a desk.
		let (right, down) = look(Some(Vec3::new(0.8, -1.4, 3.3)), Footing::Ledge);
		assert!(right > 0.3 && down > 0.3, "{right} {down}");
		let (left, _) = look(Some(Vec3::new(-0.8, -0.3, 3.3)), Footing::Open);
		assert!(left < -0.3, "{left}");
		let (_, perched) = look(None, Footing::Ledge);
		assert!(perched > 0.4, "{perched}");
		assert_eq!(look(None, Footing::Open), (0.0, 0.0));
	}

	#[test]
	fn the_head_eases_into_a_turn_and_settles_without_a_wobble() {
		let pose = HuskPose {
			locomotion: Some(HuskLocomotion {
				state: HuskMotionState::Idle,
				state_fraction: 0.0,
				support_height: -0.6,
				next_foothold: Some(Vec3::new(1.5, -0.3, 3.3)),
			}),
			..HuskPose::new(Vessel::Ape, Vec3::new(0.0, -0.3, 2.5), 0.0)
		};
		let turned = |rate: f64| {
			let mut footwork = Footwork::new(Vessel::Ape);
			(1..=(rate as usize))
				.map(|_| footwork.step(&pose, 1.0 / rate).look.0)
				.collect::<Vec<_>>()
		};
		let sixty = turned(60.0);
		let target = *sixty.last().unwrap();
		assert!(target > 0.5, "{target}");
		// It starts slowly, never passes what it looks at, and is there by
		// the end of a second.
		assert!(sixty[0] < 0.05 * target, "{} of {target}", sixty[0]);
		assert!(sixty.windows(2).all(|pair| pair[1] >= pair[0]));
		assert!(sixty.iter().all(|turn| *turn <= target + 1e-9));
		assert!((Footwork::gaze(&pose).0 - target).abs() < 0.01 * target);
		// The same at thirty and a hundred and twenty frames a second.
		for (rate, every) in [(30.0, 2), (120.0, 1)] {
			let other = turned(rate);
			for (at, turn) in sixty.iter().enumerate().skip(1).step_by(2) {
				let other = if rate < 60.0 {
					other[at / every]
				} else {
					other[2 * at + 1]
				};
				assert!(
					(turn - other).abs() < 1e-9,
					"{rate} Hz at {at}: {turn} against {other}"
				);
			}
		}
	}

	/// A walk of `vessel` straight ahead for `seconds`, at sixty steps a
	/// second, once its stride has faded in.
	fn walked(vessel: Vessel, seconds: f64) -> Vec<Carriage> {
		let mut footwork = Footwork::new(vessel);
		let speed = vessel.walk_speed();
		let mut z = 2.0;
		let frames = (seconds * 60.0).round() as usize;
		(0..frames)
			.map(|_| {
				z += speed / 60.0;
				let pose = HuskPose {
					ground: Some(-1.45),
					..HuskPose::new(vessel, Vec3::new(0.0, -1.45 + vessel.half_height(), z), 0.0)
				};
				footwork.step(&pose, 1.0 / 60.0)
			})
			.collect()
	}

	/// The average of `values`.
	fn mean(values: &[f64]) -> f64 {
		values.iter().sum::<f64>() / values.len() as f64
	}

	/// The lag, in frames, at which `follows` best matches `leads`, searched
	/// over one cycle: positive means `follows` trails `leads`.
	fn lag(leads: &[f64], follows: &[f64], most: usize) -> usize {
		let (leads, follows) = (&leads[most..], &follows[most..]);
		let mut best = (0, f64::NEG_INFINITY);
		for shift in 0..=most {
			let pairs = leads.len().min(follows.len() - shift);
			let (a, b) = (&leads[..pairs], &follows[shift..shift + pairs]);
			let (ma, mb) = (mean(a), mean(b));
			let covariance: f64 = a
				.iter()
				.zip(b)
				.map(|(a, b)| (a - ma) * (b - mb))
				.sum::<f64>()
				/ pairs as f64;
			let va: f64 = a.iter().map(|a| (a - ma).powi(2)).sum();
			let vb: f64 = b.iter().map(|b| (b - mb).powi(2)).sum();
			let correlation = if va > 1e-12 && vb > 1e-12 {
				covariance / (va / pairs as f64 * vb / pairs as f64).sqrt()
			} else {
				0.0
			};
			if correlation > best.1 {
				best = (shift, correlation);
			}
		}
		best.0
	}

	#[test]
	fn a_heavy_ape_puts_its_weight_down_and_its_head_follows_late() {
		let carriages = walked(Vessel::Ape, 4.0);
		let dips: Vec<f64> = carriages.iter().map(|carriage| -carriage.bob).collect();
		let heads: Vec<f64> = carriages.iter().map(|carriage| carriage.head_nod).collect();
		let rolls: Vec<f64> = carriages.iter().map(|carriage| carriage.roll).collect();
		assert!(
			dips.iter().copied().fold(0.0_f64, f64::max) > 0.02,
			"the ape does not put its weight down: {dips:?}"
		);
		assert!(
			rolls
				.iter()
				.copied()
				.fold(0.0_f64, |most, roll| most.max(roll.abs()))
				> 0.03,
			"the ape does not roll onto a knuckle: {rolls:?}"
		);
		let behind = lag(&dips, &heads, 20);
		assert!(behind >= 2, "the head is not late by two frames: {behind}");
		let travel = heads.iter().copied().fold(0.0_f64, f64::max)
			- heads.iter().copied().fold(f64::INFINITY, f64::min);
		assert!(travel > 0.01, "the head barely moves: {travel}");
	}

	#[test]
	fn weight_drops_on_both_contacts_and_rises_between_them() {
		for contact in [0.0, 0.5] {
			assert_eq!(weight_dip(contact, 0.0), 1.0);
			assert_eq!(weight_heave(contact), 0.0);
			assert_eq!(weight_dip(contact + 0.25, 0.0), 0.0);
			assert_eq!(weight_heave(contact + 0.25), 1.0);
		}
	}

	#[test]
	fn the_swinging_forefoot_takes_a_square_wall() {
		let pose = braced_pose(0.0);
		let point = pose.wall.unwrap().point;
		for (phase, expected) in [(0.125, -1.0), (0.625, 1.0)] {
			let mut feet = Footwork::new(Vessel::Penguin);
			feet.phase = phase;
			assert_eq!(feet.side(&PENGUIN, &pose, point), expected);
		}
	}

	#[test]
	fn a_penguin_stands_on_one_foot_at_a_time_and_its_flippers_answer() {
		let carriages = walked(Vessel::Penguin, 4.0);
		let rolls: Vec<f64> = carriages.iter().map(|carriage| carriage.roll).collect();
		let bobs: Vec<f64> = carriages.iter().map(|carriage| carriage.bob).collect();
		let widest = rolls
			.iter()
			.copied()
			.fold(0.0_f64, |most, roll| most.max(roll.abs()));
		assert!(widest > 0.08, "the penguin barely waddles: {widest}");
		// The roll is a weight transfer, not a sine: it spends more of the
		// stride on the planted foot than crossing over.
		let planted = rolls
			.iter()
			.filter(|roll| roll.abs() > 0.5 * widest)
			.count();
		assert!(
			planted * 2 > rolls.len(),
			"the penguin spends only {planted} of {} frames on a foot",
			rolls.len()
		);
		// The flipper on the unplanted side comes out, and the two answer the
		// roll in opposite directions.
		for (side, planted, free) in [(1.0, 2, 3), (-1.0, 3, 2)] {
			let mut samples = 0;
			for carriage in carriages.iter().filter(|c| side * c.roll > 0.5 * widest) {
				assert!(carriage.limbs[free].1.abs() > carriage.limbs[planted].1.abs());
				samples += 1;
			}
			assert!(samples > 0, "the penguin never rolled onto side {side}");
		}
		assert!(
			bobs.iter().copied().fold(f64::INFINITY, f64::min) < -0.01,
			"the body does not dip onto a planted foot"
		);
	}

	#[test]
	fn a_llama_neck_and_ears_trail_the_body_and_catch_up() {
		let carriages = walked(Vessel::Llama, 4.0);
		let bodies: Vec<f64> = carriages.iter().map(|carriage| carriage.pitch).collect();
		let necks: Vec<f64> = carriages.iter().map(|carriage| carriage.neck_lag).collect();
		let heads: Vec<f64> = carriages.iter().map(|carriage| carriage.head_nod).collect();
		let ears: Vec<f64> = carriages.iter().map(|carriage| carriage.ears).collect();
		let neck_lag = lag(&bodies, &necks, 20);
		let head_lag = lag(&necks, &heads, 20);
		let ear_lag = lag(&heads, &ears, 20);
		assert!(neck_lag >= 2, "the neck is not late: {neck_lag}");
		assert!(
			head_lag >= 1,
			"the head does not trail the neck: {head_lag}"
		);
		assert!(ear_lag >= 1, "the ears do not trail the head: {ear_lag}");
		for (name, values) in [("neck", &necks), ("head", &heads), ("ears", &ears)] {
			assert!(
				values.iter().copied().fold(0.0_f64, f64::max) > 0.005,
				"the {name} is stiff: {values:?}"
			);
		}
	}

	#[test]
	fn a_robot_braces_joint_by_joint_and_settles_without_a_sway() {
		let carriages = walked(Vessel::Robot, 4.0);
		let swings: Vec<f64> = carriages
			.iter()
			.map(|carriage| carriage.limbs[0].0)
			.collect();
		let bobs: Vec<f64> = carriages.iter().map(|carriage| carriage.bob).collect();
		// A jointed brace holds its swing at the end of a step, where an
		// organic limb would still be moving.
		let held = swings
			.windows(3)
			.filter(|window| (window[0] - window[2]).abs() < 0.002 && window[1].abs() > 0.1)
			.count();
		assert!(held >= 3, "the robot never braces: {held} held frames");
		// Its settle is a step, not a rocking chair: the body goes down in a
		// short drop and holds, so the deep share is briefer than an
		// organic body's.
		let deepest = bobs.iter().copied().fold(f64::INFINITY, f64::min);
		let deep = bobs.iter().filter(|bob| **bob < deepest * 0.5).count();
		assert!(deep > 0, "the robot's body does not settle");
		assert!(
			deep * 3 < bobs.len(),
			"the robot's settle is a sway: {deep} of {} frames",
			bobs.len()
		);
	}

	#[test]
	fn for_less_motion_the_secondary_motion_holds_while_the_body_still_walks() {
		let mut footwork = Footwork::new(Vessel::Llama);
		footwork.set_lively(false);
		let speed = Vessel::Llama.walk_speed();
		let mut z = 2.0;
		let mut moved = false;
		for _ in 0..120 {
			z += speed / 60.0;
			let pose = HuskPose {
				ground: Some(-1.45),
				..HuskPose::new(Vessel::Llama, Vec3::new(0.0, -0.73, z), 0.0)
			};
			let carriage = footwork.step(&pose, 1.0 / 60.0);
			assert_eq!(carriage.head_nod, 0.0);
			assert_eq!(carriage.neck_lag, 0.0);
			assert_eq!(carriage.ears, 0.0);
			moved |= carriage.limbs.iter().any(|limb| limb.0.abs() > 1e-3);
		}
		assert!(
			moved,
			"the llama still walks for a player who asked for less motion"
		);
	}

	#[test]
	fn every_walker_tucks_and_reaches_through_its_leap() {
		for vessel in [Vessel::Ape, Vessel::Llama, Vessel::Penguin, Vessel::Robot] {
			let floor = -1.45;
			let centre = floor + vessel.half_height();
			let held = |fraction, height, leaping| {
				HuskPose {
					leaping,
					ground: Some(floor),
					locomotion: Some(HuskLocomotion {
						state: HuskMotionState::Air,
						state_fraction: fraction,
						support_height: floor,
						next_foothold: None,
					}),
					..HuskPose::new(vessel, Vec3::new(0.0, height, 2.4), 0.0)
				}
			};
			let mut footwork = Footwork::new(vessel);
			let launched = footwork.step(&held(0.0, centre, true), 1.0 / 60.0);
			assert!(
				launched.squash > 1.03,
				"{vessel:?} does not push off: {}",
				launched.squash
			);
			let mut tucked = Carriage::REST;
			for _ in 0..4 {
				tucked = footwork.step(&held(0.35, centre + 0.3, true), 1.0 / 60.0);
			}
			let mut reached = Carriage::REST;
			for _ in 0..20 {
				reached = footwork.step(&held(0.95, centre, true), 1.0 / 60.0);
			}
			let (tuck, reach) = (tucked.limbs[0].0, reached.limbs[0].0);
			assert!(
				(tuck - reach).abs() > 0.3,
				"{vessel:?} does not change silhouette through the leap: {tuck} then {reach}"
			);
		}
	}

	#[test]
	fn a_leap_gathers_tucks_extends_and_recovers_in_readable_stages() {
		let vessel = Vessel::Ape;
		let floor = -1.45;
		let centre = floor + vessel.half_height();
		let held = |state, fraction, height, leaping| {
			HuskPose {
				leaping,
				ground: Some(floor),
				locomotion: Some(HuskLocomotion {
					state,
					state_fraction: fraction,
					support_height: floor,
					next_foothold: None,
				}),
				..HuskPose::new(vessel, Vec3::new(0.0, height, 2.4), 0.0)
			}
		};
		let mut footwork = Footwork::new(vessel);
		let mut sample = |pose: HuskPose| footwork.step(&pose, 1.0 / 60.0);
		// Gather: a deep crouch, held at its lowest before the push.
		let mut gathers = Vec::new();
		for step in 0..12 {
			gathers.push(sample(held(
				HuskMotionState::Crouch,
				f64::from(step) / 11.0,
				centre,
				false,
			)));
		}
		let crouched = gathers.last().unwrap().pitch;
		assert!(crouched > 0.1, "the gather does not lean: {crouched}");
		assert!(
			gathers[8..]
				.iter()
				.all(|carriage| (carriage.pitch - crouched).abs() < 0.02),
			"the gather is not held before the push: {gathers:?}"
		);
		// Flight: a tucked extreme, then an extended one, with the body's
		// trajectory in between.
		let mut air = Vec::new();
		for step in 0..60 {
			let fraction = f64::from(step) / 59.0;
			let arc = 4.0 * 0.33 * fraction * (1.0 - fraction);
			air.push(sample(held(
				HuskMotionState::Air,
				fraction,
				centre + arc,
				true,
			)));
		}
		let tucked = &air[22];
		let extended = &air[56];
		assert!(
			tucked.limbs[0].0 > 0.4 && extended.limbs[0].0 < -0.35,
			"the ape does not tuck then reach: {:?} {:?}",
			tucked.limbs[0],
			extended.limbs[0]
		);
		assert!(
			air.iter().any(|carriage| carriage.squash > 1.035),
			"the push does not stretch the body"
		);
		// Landing: the legs brace and follow through, not a snap back to rest.
		let mut landed = Carriage::REST;
		for _ in 0..4 {
			landed = sample(held(HuskMotionState::Land, 0.2, centre, false));
		}
		assert!(
			landed.limbs[0].0 < -0.15,
			"the landing does not brace: {:?}",
			landed.limbs[0]
		);
		let mut recovered = landed;
		for _ in 0..12 {
			recovered = sample(held(HuskMotionState::Recover, 1.0, centre, false));
		}
		assert!(
			(recovered.squash - 1.0).abs() < 0.02,
			"the recovery does not settle: {}",
			recovered.squash
		);
	}

	/// The rules' brace of a penguin on a wall 3.95 m ahead, `fraction`
	/// through it: its foot planted a hip's height up the face, its body
	/// rising onto it.
	fn braced_pose(fraction: f64) -> HuskPose {
		let support = -1.45;
		let profile = Vessel::Penguin.locomotion();
		let body = profile.body_height;
		let half = profile.half_height();
		let plant = reapers_rules::WallKickRules::PLANT_SHARE * body;
		let start = support + half;
		let end = support + plant + half;
		let face = 3.95;
		let standoff = profile.foot_radius + reapers_rules::WallKickRules::STANDOFF_GAP;
		HuskPose {
			wall: Some(reapers_rules::WallContact {
				point: Vec3::new(0.5, support + plant, 3.95),
				normal: Vec3::new(0.0, 0.0, -1.0),
				height: plant,
			}),
			scale: body / (2.0 * Vessel::Penguin.half_height()),
			ground: Some(support),
			locomotion: Some(HuskLocomotion {
				state: HuskMotionState::Crouch,
				state_fraction: fraction,
				support_height: support,
				next_foothold: None,
			}),
			..HuskPose::new(
				Vessel::Penguin,
				Vec3::new(0.5, start + (end - start) * fraction, face - standoff),
				0.0,
			)
		}
	}

	/// The front of the planted sole after `carriage` has swung its limb.
	fn sole_after(plant: WallPlant, carriage: &Carriage) -> Vec3 {
		let brace = build(Vessel::Penguin)
			.unwrap()
			.brace
			.unwrap()
			.on_side(plant.side);
		let (swing, spread) = carriage.limbs[plant.limb];
		turned(brace.hip, brace.toe, swing, spread)
	}

	#[test]
	fn a_husk_reaches_a_measured_wall_only_while_it_braces_on_one() {
		let mut footwork = Footwork::new(Vessel::Penguin);
		// No wall, no plant, however hard it crouches.
		let pose = penguin(Vec3::new(0.0, -1.2, 2.0), HuskMotionState::Crouch, 0.5);
		for _ in 0..4 {
			footwork.step(&pose, FRAME);
			assert!(footwork.wall_plant().is_none());
		}
		// Braced on the measured face, the foot reaches over the last of
		// the brace, moves there without a jump, and is on the face at its
		// end.
		let mut footwork = Footwork::new(Vessel::Penguin);
		let mut last_z: Option<f64> = None;
		let mut first_gap: Option<f64> = None;
		let mut end_gap: Option<f64> = None;
		for step in 0..=24 {
			let fraction = f64::from(step) / 24.0;
			let pose = braced_pose(fraction);
			let carriage = footwork.step(&pose, FRAME);
			let Some(plant) = footwork.wall_plant() else {
				assert!(fraction < PLANT_LATE, "no plant at {fraction}");
				continue;
			};
			assert_eq!(plant.side, -1.0);
			assert_eq!(plant.limb, 1);
			assert!(
				(plant.weight - smooth((fraction - PLANT_LATE) / (1.0 - PLANT_LATE))).abs() < 1e-9
			);
			let toe = sole_after(plant, &carriage);
			if let Some(before) = last_z {
				assert!(
					(toe.z - before).abs() < 0.25,
					"the foot jumps from {before} to {} at {fraction}",
					toe.z
				);
			}
			last_z = Some(toe.z);
			let contact = Footwork::in_body(&pose, pose.wall.unwrap().point);
			let (toe_y, toe_z) =
				swayed(toe.y, toe.z, carriage.pitch, Vessel::Penguin.half_height());
			let gap = (toe_y - contact.y).hypot(toe_z - contact.z);
			first_gap = first_gap.or(Some(gap));
			end_gap = Some(gap);
		}
		let first = first_gap.expect("the foot reaches");
		let end = end_gap.expect("the foot reaches");
		assert!(
			end < first,
			"the foot does not reach the face: {first} then {end}"
		);
		assert!(
			end < 0.10,
			"the foot ends {end} model units from the contact"
		);

		// A player who asked for less motion still sees the plant: it is the
		// action, not the liveliness around it, and it holds the same pose.
		let mut steady = Footwork::new(Vessel::Penguin);
		steady.set_lively(false);
		steady.set_bouncy(false);
		let mut steady_toe = None;
		for step in 0..=24 {
			let fraction = f64::from(step) / 24.0;
			let carriage = steady.step(&braced_pose(fraction), FRAME);
			steady_toe = steady
				.wall_plant()
				.map(|plant| sole_after(plant, &carriage));
		}
		assert!((steady_toe.expect("a steady plant").z - last_z.expect("a plant")).abs() < 1e-9);
	}

	#[test]
	fn a_bird_has_no_foot_to_put_on_a_wall() {
		assert!(build(Vessel::Bird).unwrap().brace.is_none());
		let mut footwork = Footwork::new(Vessel::Bird);
		let pose = HuskPose {
			wall: Some(reapers_rules::WallContact {
				point: Vec3::new(0.0, 0.0, 3.0),
				normal: Vec3::new(0.0, 0.0, -1.0),
				height: 0.2,
			}),
			..HuskPose::new(Vessel::Bird, Vec3::new(0.0, -0.2, 2.0), 0.0)
		};
		for _ in 0..4 {
			footwork.step(&pose, FRAME);
			assert!(footwork.wall_plant().is_none());
		}
	}
}
