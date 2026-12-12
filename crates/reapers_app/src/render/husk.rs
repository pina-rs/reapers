//! One husk: a collection's creature, dressed as one NFT. The Flutter
//! `HuskRig`.
//!
//! The rig only ever draws what the rules say. It is told where the husk is
//! with [`HuskRig::place`], what it is doing with [`HuskRig::animate`], and
//! what happened with [`HuskRig::flash`], [`HuskRig::hit`] and
//! [`HuskRig::dissolve`]; it decides nothing about the hunt. How it acts that
//! out is [`super::reaction::HuskReaction`]'s.
//!
//! A creature is built from rigid parts on pivots, and has no clips. The
//! creature moves whole: it rises and falls with each step or wingbeat,
//! leans and twists from blows, squashes as it is struck, and is dragged up
//! the reaping arc. Its own pivots move by part offsets, which the host
//! eases between ticks: its legs keep step with the ground it covers, it
//! crouches, stretches, tucks and reaches through a leap, and its head
//! looks where it is going ([`super::gait`]). Its face acts out its plight:
//! the jaw drops, the eyes widen and squeeze, the brows lift and knit, and
//! the head shivers and is thrown back by a blow. What hangs loose follows
//! the body on a spring: a tail swings out behind a turn and lags the walk,
//! wings beat in time with the body's rise. Its shadow stays on the surface
//! under it, whatever the body does above.
//!
//! None of that reaches a seal: the seals hang from the body itself, never
//! from a part the face or a tail moves, so while a ward holds they stay
//! where the rules hold them.

use leptoskit::scene3d::MaterialOverride;
use leptoskit::scene3d::NodeId;
use leptoskit::scene3d::Op;
use leptoskit::scene3d::PrintOverride;
use leptoskit::scene3d::PrintTarget;
use leptoskit::scene3d::Transform;
use leptoskit::scene3d::client::Scene;
use reapers_rules::Gait;
use reapers_rules::HuntRules;
use reapers_rules::HuskMotionState;
use reapers_rules::HuskPose;
use reapers_rules::Nft;
use reapers_rules::NftLook;
use reapers_rules::Vec3;
use reapers_rules::Vessel;
use reapers_rules::wrap_angle;

use super::gait::Carriage;
use super::gait::Footwork;
use super::gait::MAX_LIMBS;
use super::gait::smooth;
use super::parts::parts;
use super::print::HuskInk;
use super::print::Inking;
use super::reaction::HuskPlight;
use super::reaction::HuskReaction;
use super::spring::Spring;
use crate::ink;
use crate::theme::Rgb;

/// The model of one vessel.
pub fn husk_model(vessel: Vessel) -> String {
	format!("models/husk_{}.glb", vessel.name())
}

/// What a husk is doing, as far as showing it goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HuskMood {
	/// How fast it is covering ground, in metres a second.
	pub speed: f64,
	/// How wide its mouth is open, from 0 to 1.
	pub gape: f64,
	/// Whether it is frozen in ice.
	pub frozen: bool,
	/// Whether it is burning.
	pub burning: bool,
}

/// What ice and fire do to a husk's own colours before they are washed: ice
/// pales and blues them, fire reddens them.
const ICE: Rgb = Rgb::from_hex(0x008C_BFF2);
const EMBER: Rgb = Rgb::from_hex(0x00FF_5C14);

/// How fast a strike's swell fades, as a share lost each second.
const FLASH_DECAY: f64 = 7.0;
/// How many times a second the line boils through a windup: every eight
/// frames (§4.5).
const BOIL_RATE: f64 = 7.5;
/// How long a blow prints the husk over-inked: four frames.
pub const PRINT_SECONDS: f64 = 4.0 / 60.0;
/// The least time from one print's start to the next: the husk can fill
/// much of the screen, and nothing may flash more than three times a second
/// (art bible §1, "No flash"; WCAG 2.3.1). A faster blow still swells it.
const PRINT_GAP: f64 = 1.0 / 3.0;

/// How much of its coming together a husk spends rising out of the floor as
/// a blot of its deep ink, and how flat the blot is when it starts. Its
/// plates are pulled over it standing (see [`HuskInk`]).
const BLOT_SHARE: f64 = 0.3;
const BLOT_FLATTEST: f64 = 0.04;
/// How much of it shows behind something in the room: a trace, not a body.
const HIDDEN_OPACITY: f32 = 0.08;

/// How dark a shadow is at its darkest, under a body standing on it.
const SHADOW_OPACITY: f64 = 0.55;
/// The most a gathering or landing body is compressed to meet the surface it
/// stands on, as a share of its height: the rules may lower its middle by
/// most of a half height in a hard landing, and the sole must not pass
/// through the floor to draw that.
const CONTACT_LEAST: f64 = 0.4;
/// The shadow's strength and width under feet that touch the ground,
/// and under a body [`SHADOW_FADE_HEIGHT`] or more above it: tight and dark
/// at contact, broad and faint in the air.
const SHADOW_CONTACT: f64 = 1.15;
const SHADOW_FAINTEST: f64 = 0.35;
const SHADOW_TIGHTEST: f64 = 0.9;
const SHADOW_WIDEST: f64 = 1.5;
const SHADOW_FADE_HEIGHT: f64 = 0.8;

/// A move longer than this, in metres, from where the body is drawn to where
/// the rules put it is the husk set down somewhere new: it is drawn there at
/// once, not carried.
const CARRY_TELEPORT: f32 = 0.5;

/// No turn at all.
const IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// How far each loose part moves, within the ranges the models are built
/// to take (`art/blender/README.md`): the jaw drops 43°, the brows turn
/// about 34° and rise or fall a twentieth of the half height, the tail
/// swings 27° either way, the wings beat from 20° below rest to 37° above,
/// limbs swing 47° at most and the head turns 20° and tips 14° beyond its
/// gaze.
const JAW_DROP: f64 = 0.75;
const BROW_MOST: f64 = 0.59;
const TAIL_MOST: f64 = 0.47;
const WING_LOWEST: f64 = -0.34;
const WING_HIGHEST: f64 = 0.64;
/// The quickest the wings beat, in beats a second. Each beat swings them
/// over their whole range, and a slow display draws only thirty frames a
/// second: a quicker beat would flicker there, as a quicker stride would.
const WING_MOST_BEATS: f64 = 4.0;
/// How far a wingbeat lifts the body, in metres, and pitches it, in
/// radians: the rise is the downstroke, so the body is carried by the
/// stroke rather than bobbing on a clock of its own.
const WING_LIFT: f64 = 0.035;
const WING_PITCH: f64 = 0.05;
pub(crate) const LIMB_MOST: f64 = 0.82;
const HEAD_TURN_MOST: f64 = 0.35;
const HEAD_TIP_MOST: f64 = 0.24;
/// How stiff a tail is, as the frequency of the spring it follows the body
/// on, and how far it swings with each step.
const TAIL_FREQUENCY: f64 = 2.0;
const TAIL_WAG: f64 = 0.22;
/// A turn of the body quicker than this in one frame, in radians, is the
/// husk set down facing somewhere new: its tail is set down with it.
const TAIL_TELEPORT: f64 = 1.5;

/// How many of the face's pivots and loose parts a creature can have.
const FACE_PARTS: usize = 10;

/// Which of the face's pivots and loose parts a creature has, beyond its
/// head, jaw and brows, which every creature has.
#[allow(
	clippy::struct_excessive_bools,
	reason = "each says whether one named part is on the model, not a decision"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Features {
	/// A band of eyes scaled in height only, rather than two eyes.
	band: bool,
	tail: bool,
	wings: bool,
	/// A pair of ears on pivots that trail the head.
	ears: bool,
}

/// The face and loose parts of `vessel`, or nothing for a stack of relics.
const fn features(vessel: Vessel) -> Option<Features> {
	let (band, tail, wings, ears) = match vessel {
		Vessel::Ape | Vessel::Robot => (false, false, false, false),
		Vessel::Llama => (false, true, false, true),
		Vessel::Penguin => (false, true, false, false),
		Vessel::Bird => (true, true, true, false),
		Vessel::ReliquaryStack => return None,
	};
	Some(Features {
		band,
		tail,
		wings,
		ears,
	})
}

/// What a husk's face and loose parts show at one instant, on top of its
/// walk.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Expression {
	/// How far the jaw has dropped, in radians.
	jaw: f64,
	/// The eyes' width and height, as scales.
	eyes: (f64, f64),
	/// The brows' roll, positive lifting the inner ends, and their rise as a
	/// share of the half height.
	brow_tilt: f64,
	brow_lift: f64,
	/// Laid on the gaze: a shiver to the right and a tip down.
	head: (f64, f64),
	/// The tail's swing to the creature's left, in radians.
	tail: f64,
	/// The wings, raised above rest, in radians.
	wings: f64,
	/// How far the wings are swept back on the upstroke, in radians.
	wing_fold: f64,
	/// The ears' tip beyond the head, in radians.
	ears: f64,
	/// How far the limbs flail beyond their gait, in radians.
	flail: f64,
}

impl Expression {
	/// A calm face, every part at rest.
	const REST: Self = Self {
		jaw: 0.0,
		eyes: (1.0, 1.0),
		brow_tilt: 0.0,
		brow_lift: 0.0,
		head: (0.0, 0.0),
		tail: 0.0,
		wings: 0.0,
		wing_fold: 0.0,
		ears: 0.0,
		flail: 0.0,
	};
}

/// One husk in a scene.
#[derive(Debug)]
#[allow(
	clippy::struct_excessive_bools,
	reason = "each says one thing about the husk's state, not flags for the same decision"
)]
pub struct HuskRig {
	/// The group placed where the rules put the husk.
	pub root: NodeId,
	/// The group between the placement and the model, carrying the rise and
	/// fall of a step and the lean of a blow.
	lift: NodeId,
	/// The model.
	pub body: NodeId,
	/// The model's shadow, a second instance under the root so the lift
	/// cannot tip or squash it. Every part but its own patch is hidden.
	shadow: NodeId,
	pub vessel: Vessel,
	look: NftLook,
	/// The light of the reaper who hunts it, which its colours never wear.
	player: Option<Rgb>,
	/// The colour this husk glows: the light in its eyes.
	pub light: [f32; 3],
	reaction: HuskReaction,
	/// The way from the player to the husk, flat, in the model's frame.
	away: (f64, f64),
	stride: f64,
	effort: f64,
	punch: f64,
	/// How long a blow's print has left, in seconds; how long since the last
	/// one began; and how long the husk is held still by a blow.
	print: Option<f64>,
	since_print: f64,
	stopped: f64,
	frost: f64,
	burn: f64,
	tuck: f64,
	leaping: bool,
	grounded: bool,
	dissolved: f64,
	/// Whether something in the room stands in front of it.
	hidden: bool,
	/// How strong its shadow is against [`SHADOW_OPACITY`], by how high the
	/// body is above it.
	shadow_fade: f64,
	/// Where the rules last put it, and which way it faces.
	placed: Option<([f32; 3], f32)>,
	/// Where it was drawn when the rules last moved it, and how far it has
	/// been carried since toward where they put it, from 0 to 1: the rules
	/// move it sixty times a second, and the display draws it in between.
	carried_from: Option<([f32; 3], f32)>,
	carried: f64,
	/// What the rules last said of it.
	pose: Option<HuskPose>,
	/// Its walk, its leaps and its gaze.
	gait: Footwork,
	/// The last way the body was carried, kept while frozen so its legs and
	/// gaze hold where the ice caught them.
	carriage: Carriage,
	/// Whether its model has a shadow to keep on the ground.
	has_shadow: bool,
	/// How long its line has boiled through this windup, in seconds, and
	/// the boil's step last sent.
	boil: f64,
	boiled: Option<u8>,
	/// The shadow's place, kept for the tests that hold it flat.
	shadow_placed: Transform,
	/// The part offsets last sent, so a still husk sends none: each limb,
	/// the head, the neck, and the shadow's place and look.
	posed: Posed,
	/// Whether the last frame was frozen, so the pins that hold the pose
	/// are sent once when the ice lands and not again while it holds.
	frozen: bool,
	/// Where the player stands in the scene's space: zero, unless the
	/// platform draws the scene from its own view of the room.
	origin: [f32; 3],
	/// What was last sent, so a still husk sends nothing.
	sent: Option<(Transform, Transform, [i32; 6])>,
	/// Whether what is only for liveliness moves: the tail's swing, the
	/// wings' beat, the head's shiver and snap and the limbs' flail. Off for
	/// a player who asked for less motion, read again every frame so a
	/// change of the setting mid-hunt takes at once.
	lively: bool,
	/// Its face and loose parts, kept while frozen so the ice holds them.
	expression: Expression,
	/// The body's heading, wound on rather than wrapped, and the tail's
	/// spring following it.
	heading: Option<f64>,
	tail: Spring,
	/// How far the wings have beaten, in beats.
	beat: f64,
}

impl HuskRig {
	/// Queues the ops that bring a husk of `vessel` dressed as `nft` into
	/// `scene`, hidden until it is placed. A creature is one NFT, its
	/// colours and the thing it wears; a rift's husk is the reliquary stack,
	/// lit in its first relic's light.
	pub fn spawn(scene: &Scene, vessel: Vessel, nft: &Nft) -> Self {
		let look = NftLook::of(nft);
		let model_path = husk_model(vessel);
		let model_parts = parts(&model_path);
		let model = scene.load(model_path);
		let root = scene.group();
		let lift = scene.spawn_in(None, Some(root));
		let body = scene.spawn_in(Some(model), Some(lift));
		// The rules place the husk by the middle of its body, so the
		// renderer's own shadow, which falls at the origin, would fall
		// inside it: the model's own patch under its feet is used instead.
		// It hangs from the root, not the lift, so a lean or a squash never
		// tips it, and its instance draws nothing but that patch.
		let shadow = scene.spawn_in(Some(model), Some(root));
		scene.push(Op::SetShadow {
			node: body,
			cast: false,
		});
		scene.push(Op::SetShadow {
			node: shadow,
			cast: false,
		});
		scene.set_part_visible(body, "shadow", false);
		let mut has_shadow = false;
		for (material, nodes) in model_parts {
			if *material == "shadow" {
				has_shadow = true;
				continue;
			}
			for node in *nodes {
				scene.set_part_visible(shadow, *node, false);
			}
		}
		for worn in 1..=NftLook::TRAIT_COUNT {
			scene.set_part_visible(body, format!("trait_{worn}"), worn == look.trait_index);
		}
		let light = ink::linear(Rgb::from_hex(look.accent));
		let rig = Self {
			root,
			lift,
			body,
			shadow,
			vessel,
			look,
			player: None,
			light,
			reaction: HuskReaction::default(),
			away: (0.0, 1.0),
			stride: 0.0,
			effort: 0.0,
			punch: 0.0,
			print: None,
			since_print: f64::INFINITY,
			stopped: 0.0,
			frost: 0.0,
			burn: 0.0,
			tuck: 0.0,
			leaping: false,
			grounded: true,
			dissolved: 0.0,
			hidden: false,
			shadow_fade: 1.0,
			placed: None,
			carried_from: None,
			carried: 1.0,
			pose: None,
			gait: Footwork::new(vessel),
			carriage: Carriage::REST,
			has_shadow,
			boil: 0.0,
			boiled: None,
			shadow_placed: Transform::IDENTITY,
			posed: Posed::default(),
			frozen: false,
			origin: [0.0; 3],
			sent: None,
			lively: !crate::platform::reduced_motion(),
			expression: Expression::REST,
			heading: None,
			tail: Spring::new(TAIL_FREQUENCY, 0.0),
			beat: 0.0,
		};
		rig.style(scene);
		scene.set_visible(root, false);
		rig
	}

	/// How the husk prints now (art bible §3.6): its NFT's colours, frosted
	/// or burning, washed for the reaper who hunts it, struck, and as many of
	/// its plates as are down.
	fn inking(&self) -> HuskInk {
		let shifted = |colour: u32| {
			Rgb::from_hex(colour)
				.lerp(ICE, 0.6 * self.frost)
				.lerp(EMBER, 0.5 * self.burn)
		};
		HuskInk {
			body: shifted(self.look.body),
			trim: shifted(self.look.trim),
			detail: shifted(self.look.detail),
			player: self.player,
			struck: self.print.is_some(),
			plates: 1.0 - self.dissolved,
		}
	}

	/// The patch under it: darkest under a body standing on it, gone as the
	/// husk comes apart.
	fn shadow_material(&self) -> MaterialOverride {
		MaterialOverride {
			opacity: Some(
				(SHADOW_OPACITY * self.shadow_fade * (1.0 - self.dissolved)).min(1.0) as f32,
			),
			..MaterialOverride::default()
		}
	}

	/// Prints the body, and the shadow's instance, as the husk now is. A
	/// husk coming together or apart is printed plate by plate, always
	/// opaque, so it keeps its line and never shows what is inside it; only
	/// one behind something in the room is see-through.
	fn style(&self, scene: &Scene) {
		let model = husk_model(self.vessel);
		let inking = Inking::Husk(self.inking());
		super::print::print(scene, self.body, &model, &inking);
		super::print::print(scene, self.shadow, &model, &inking);
		scene.set_material(
			self.body,
			None,
			MaterialOverride {
				opacity: Some(if self.dissolved >= 1.0 {
					0.0
				} else if self.hidden {
					HIDDEN_OPACITY
				} else {
					1.0
				}),
				..MaterialOverride::default()
			},
		);
		if self.has_shadow {
			scene.set_material(self.shadow, Some("shadow"), self.shadow_material());
		}
	}

	/// Sees the husk as a reaper whose light is `player` sees it: none of its
	/// colours wears that light (§3.6).
	pub fn seen_by(&mut self, scene: &Scene, player: Rgb) {
		if self.player != Some(player) {
			self.player = Some(player);
			self.style(scene);
		}
	}

	/// Puts the husk where the rules say it is, facing the way they say.
	pub fn place(&mut self, pose: &HuskPose) {
		self.place_from(pose, Vec3::ZERO);
	}

	/// Places the husk and directs its response away from the current eye.
	pub fn place_from(&mut self, pose: &HuskPose, eye: Vec3) {
		self.pose = Some(*pose);
		let at = pose.position;
		self.leaping = pose.leaping;
		self.grounded = pose.ground.is_some() && !pose.leaping;
		let away = (pose.position.x - eye.x, pose.position.z - eye.z);
		let length = away.0.hypot(away.1);
		if length > 1e-6 {
			// Into the model's frame, which faces −z.
			let turn = std::f64::consts::PI - pose.heading;
			let (sin, cos) = turn.sin_cos();
			let (x, z) = (away.0 / length, away.1 / length);
			self.away = (x * cos + z * sin, -x * sin + z * cos);
		}
		let placed = (
			// The hunt's space has z ahead of the player; the scene's, as
			// glTF's, has the viewer looking down −Z.
			[at.x as f32, at.y as f32, -at.z as f32],
			heading_yaw(pose.heading),
		);
		if let Some(before) = self.placed
			&& before != placed
		{
			// Carried on from wherever it is drawn now, unless it was set down
			// somewhere new.
			let drawn = self.drawn_place();
			let jumped = (0..3)
				.map(|axis| (placed.0[axis] - drawn.0[axis]).powi(2))
				.sum::<f32>()
				.sqrt()
				> CARRY_TELEPORT;
			self.carried_from = (!jumped).then_some(drawn);
			self.carried = if jumped { 1.0 } else { 0.0 };
		}
		self.placed = Some(placed);
	}

	/// Where the body is drawn and which way it faces: on its way from where
	/// it was drawn when the rules last moved it to where they put it, over
	/// one of their ticks.
	fn drawn_place(&self) -> ([f32; 3], f32) {
		let Some(placed) = self.placed else {
			return ([0.0; 3], 0.0);
		};
		let Some(from) = self.carried_from else {
			return placed;
		};
		let share = self.carried.clamp(0.0, 1.0) as f32;
		let turn = wrap_angle(f64::from(placed.1 - from.1)) as f32;
		(
			[0, 1, 2].map(|axis| from.0[axis] + (placed.0[axis] - from.0[axis]) * share),
			from.1 + turn * share,
		)
	}

	/// Stands the player at `origin` in the scene's space. The rules place a
	/// husk around a player at the origin; where the platform draws the
	/// scene over its camera picture, from where the phone really is, the
	/// husk is placed around the phone instead.
	pub fn set_origin(&mut self, origin: [f32; 3]) {
		self.origin = origin;
	}

	/// Where the player stands in the scene's space: see
	/// [`set_origin`](Self::set_origin).
	pub const fn origin(&self) -> [f32; 3] {
		self.origin
	}

	/// A blow lands: on seal `seal` when it struck one, or the body as a
	/// whole. `strength` runs from 0 to 1, and a `heavy` blow stops time
	/// for an instant.
	pub fn hit(&mut self, seal: Option<usize>, strength: f64, heavy: bool) {
		let seals = self.vessel.seals();
		let widest = seals
			.iter()
			.fold(0.0_f64, |widest, spec| widest.max(spec.offset.x.abs()));
		let side = match seal {
			Some(seal) if widest > 0.0 && seal < seals.len() => seals[seal].offset.x / widest,
			_ => 0.0,
		};
		self.reaction
			.hit(self.away.1.atan2(self.away.0), side, strength, heavy);
	}

	/// Swells the husk for an instant, as a strike lands. `strength` runs
	/// from 0 to 1. Print has no tone to flash it with: a blow that lands
	/// prints it over-inked instead ([`Self::print`]).
	pub fn flash(&mut self, strength: f64) {
		self.punch = self.punch.max(strength);
	}

	/// Prints the husk over-inked for [`PRINT_SECONDS`], each band a step
	/// deeper and its line pressed, as a blow lands (art bible §11.2); no
	/// sooner than [`PRINT_GAP`] after the last print began. A player who
	/// asks for less motion gets the splat without the husk changing colour
	/// (§14); every blow still swells it.
	pub fn print(&mut self) {
		self.punch = 1.0;
		if crate::platform::reduced_motion() || self.since_print < PRINT_GAP {
			return;
		}
		self.print = Some(PRINT_SECONDS);
		self.since_print = 0.0;
	}

	/// Holds the husk's animation still for `frames` sixtieths of a second,
	/// as a blow lands: the impact frame, on the husk alone (art bible §11.2).
	/// Its reaction, gait, face and flash hold; where the rules put it does
	/// not, so a husk on the move goes on being carried with them.
	pub fn stop(&mut self, frames: u32) {
		self.stopped = self.stopped.max(f64::from(frames) / 60.0);
	}

	/// Whether a blow prints the husk over-inked now.
	#[cfg(test)]
	pub fn struck(&self) -> bool {
		self.print.is_some()
	}

	/// How long the husk is still held for, in frames at sixty a second.
	#[cfg(test)]
	pub fn held_frames(&self) -> f64 {
		self.stopped * 60.0
	}

	/// Counts a blow's hold and print down by `delta` seconds, and returns
	/// the time the husk's own motion moves on: none through an impact frame.
	/// The print counts down through the hold, so it shows for its frames
	/// whatever the hold. Each is counted in whole frames: one with less than
	/// half a frame left is over.
	fn hold(&mut self, delta: f64) -> f64 {
		let stopping = self.stopped > delta / 2.0;
		self.stopped = (self.stopped - delta).max(0.0);
		self.since_print += delta;
		self.print = self
			.print
			.map(|left| left - delta)
			.filter(|left| *left > -delta / 2.0);
		if stopping { 0.0 } else { delta }
	}

	/// How much of the husk has come apart, from 0 (whole) to 1 (gone): its
	/// plates lift off it one by one, and what is left sinks away.
	pub fn dissolve(&mut self, amount: f64) {
		self.dissolved = amount.clamp(0.0, 1.0);
	}

	/// Whether something in the room stands between it and the player: only
	/// a trace of it shows.
	pub fn hide(&mut self, hidden: bool) {
		self.hidden = hidden;
	}

	/// How tall the blot of it stands against its whole height: rising out of
	/// the floor, or sinking back into it. Its colours alone tell it to a
	/// player who asked for less motion.
	fn blot(&self) -> f64 {
		if !self.lively {
			return 1.0;
		}
		let share = smooth(((1.0 - self.dissolved) / BLOT_SHARE).clamp(0.0, 1.0));
		BLOT_FLATTEST + (1.0 - BLOT_FLATTEST) * share
	}

	/// How the body is carried about its feet this frame: its step's rise
	/// and fall, the lean and twist of blows and of its own gait, and its
	/// squash and stretch.
	fn carry(&self, carriage: &Carriage, plight: HuskPlight) -> Transform {
		let walks = self
			.gait
			.build()
			.is_some_and(|build| !build.limbs.is_empty());
		let reaction = &self.reaction;
		let still = 1.0 - self.frost;
		let half_height = self.vessel.half_height();
		let wings = self.gait.build().is_some_and(|build| build.motion.wings);
		let stroke = if self.lively && !(plight.fighting && plight.ward_holds()) {
			(std::f64::consts::TAU * self.beat).sin()
		} else {
			0.0
		};
		let step = if self.tuck > 0.5 {
			0.0
		} else if wings {
			// The downstroke carries the body; the wing tuck through a leap
			// leaves the rules' arc alone.
			WING_LIFT * stroke * (1.0 - self.tuck)
		} else if walks {
			carriage.bob * half_height
		} else {
			0.03 * self.effort * (self.stride * 2.0).sin().abs()
		};
		// A gathering or landing body is compressed onto the surface it
		// stands on rather than sunk through it: the rules lower its middle,
		// and the rig keeps the sole on the real support.
		let (contact, grounded) = self.contact();
		let lift = step + grounded + reaction.rise() * 2.0 * half_height * still;
		// Tipped by blows and staggering, and pulled over towards the
		// reaper as the reap drags it up the arc; turned about its feet so
		// that it rocks rather than spins about its middle. Its own gait
		// rolls it from foot to foot and tips it into a leap, and a bird's
		// body pitches with the stroke that carries it.
		let wing_pitch = if wings && self.tuck <= 0.5 {
			WING_PITCH * stroke
		} else {
			0.0
		};
		let lean_x = (reaction.lean_x() - self.away.0 * reaction.drag() + carriage.roll) * still;
		let lean_z =
			(reaction.lean_z() - self.away.1 * reaction.drag() + carriage.pitch + wing_pitch)
				* still;
		let squash = (1.0 + reaction.squash() * still) * carriage.squash * contact;
		let feet = if self.vessel.gait() == Gait::Air {
			0.0
		} else {
			half_height
		};
		let twist = reaction.twist() * still
			+ 0.08 * self.effort * (self.stride).sin() * still
			+ 0.4 * reaction.flail() * still;
		sway(lift, feet, lean_x, lean_z, twist, squash, self.blot())
	}

	/// A gathering or landing body on the room's grid, turned from the rules'
	/// lowered middle into contact compression: the centre stays where the
	/// rules put it, the sole stays on the support beneath it, and the
	/// difference is drawn as squash. Answers that squash and the lift that
	/// keeps the sole on the surface, in the model's own units.
	///
	/// It is left alone in the air, where the rules' arc is the pose, and on
	/// a measured wall, where the planted foot is the one contact that
	/// matters.
	fn contact(&self) -> (f64, f64) {
		let Some(pose) = self.pose else {
			return (1.0, 0.0);
		};
		let Some(ground) = pose.ground else {
			return (1.0, 0.0);
		};
		let Some(locomotion) = pose.locomotion else {
			return (1.0, 0.0);
		};
		let lowering = matches!(
			locomotion.state,
			HuskMotionState::Crouch | HuskMotionState::Land
		);
		if !lowering || pose.wall.is_some() {
			return (1.0, 0.0);
		}
		let half = pose.half_height();
		let dip = ground + half - pose.position.y;
		if dip <= 1e-9 || half <= 1e-6 {
			return (1.0, 0.0);
		}
		// The body swells a little on a blow; the sole is kept on the ground
		// at whatever size it is drawn.
		let size = pose.scale * (1.0 + self.punch * 0.06);
		let feet = self.vessel.half_height();
		let squash = (1.0 - dip / half).clamp(CONTACT_LEAST, 1.0);
		let lift = (dip + (size - pose.scale) * feet) / size.max(1e-6);
		(squash, lift)
	}

	/// Advances everything about the husk that is only for show, and queues
	/// what changed.
	pub fn animate(&mut self, scene: &Scene, delta: f64, mood: HuskMood, plight: HuskPlight) {
		// Until it has somewhere to be, a husk is not there at all.
		if self.placed.is_none() {
			return;
		}
		self.lively = !crate::platform::reduced_motion();
		self.gait.set_lively(self.lively);
		// The seals are drawn where the rules put them: while the ward
		// holds, nothing that moves the body under them may play.
		self.gait.set_bouncy(!plight.ward_holds());
		// Where the rules put it moves on in real time, held or not: a hold
		// stops what the husk does, never where it is, or it would stand
		// still and then leap the hold's whole way in one frame, off its
		// splat. Carried toward their place over one of their ticks, so a
		// display faster than the rules draws it moving, not stepping.
		self.carried = (self.carried + delta * HuntRules::TICK_RATE as f64).min(1.0);
		let delta = self.hold(delta);
		let reaction = &mut self.reaction;
		reaction.step(delta, plight);
		let played = delta * reaction.time_scale();
		let frozen = mood.frozen;
		self.punch *= (-FLASH_DECAY * delta).exp();
		approach(
			&mut self.frost,
			f64::from(u8::from(mood.frozen)),
			if mood.frozen { 6.0 } else { 2.5 },
			delta,
		);
		approach(
			&mut self.burn,
			f64::from(u8::from(mood.burning)),
			if mood.burning { 10.0 } else { 3.0 },
			delta,
		);
		if !frozen {
			self.pass(mood, delta, played);
		}
		let carriage = match self.pose {
			Some(pose) if !frozen => {
				let carriage = self.gait.step(&pose, played);

				self.carriage = carriage;

				carriage
			}
			Some(_) => self.carriage,
			None => Carriage::REST,
		};
		let placed = self.drawn_place();
		if !frozen {
			self.express(&carriage, f64::from(placed.1), mood, played);
		}
		let lift_transform = self.carry(&carriage, plight);
		// The rules' size for the body: a husk on a room's grid is the
		// smaller creature of the v2 table.
		let size = self.pose.map_or(1.0, |pose| pose.scale) * (1.0 + self.punch * 0.06);
		let root = Transform::from_translation(
			self.origin[0] + placed.0[0],
			self.origin[1] + placed.0[1],
			self.origin[2] + placed.0[2],
		)
		.with_yaw(placed.1)
		.with_scale(size as f32);
		let ground = self.pose.and_then(|pose| pose.ground);
		// A husk walking the room's grid keeps its shadow through a leap,
		// on the surface it left until it crosses onto the next.
		let shadowed = match self.pose.and_then(|pose| pose.locomotion) {
			Some(_) => ground.is_some(),
			None => self.grounded,
		};
		let shadow = self.has_shadow
			&& shadowed
			&& self.dissolved < 1.0
			&& ground.is_some_and(|ground| self.pin_shadow(scene, ground, placed.0[1], size));
		// Materials change in steps fine enough to see, coarse enough that
		// a husk at rest sends nothing.
		let quantum = |value: f64| (value * 40.0).round() as i32;
		let looks = [
			quantum(self.frost),
			quantum(self.burn),
			quantum(self.dissolved),
			i32::from(shadow),
			i32::from(self.print.is_some()),
			i32::from(self.hidden),
		];
		let changed = self.sent.map(|(_, _, sent)| sent != looks);
		if self.sent.map(|(sent, ..)| sent) != Some(root) {
			scene.set_transform(self.root, root);
		}
		if self.sent.map(|(_, sent, _)| sent) != Some(lift_transform) {
			scene.set_transform(self.lift, lift_transform);
		}
		self.restyle(
			scene,
			changed != Some(false),
			shadow,
			quantum(self.shadow_fade),
		);
		self.boil(scene, delta, plight);
		self.pin_or_pose(scene, &carriage, delta, frozen);
		if self.sent.is_none() {
			scene.set_visible(self.root, true);
		}
		self.sent = Some((root, lift_transform, looks));
	}

	/// Prints the husk afresh when how it looks has `changed`, and keeps its
	/// shadow's strength, `shadow_look`, when only that moved.
	fn restyle(&mut self, scene: &Scene, changed: bool, shadow: bool, shadow_look: i32) {
		if changed {
			self.style(scene);
			scene.set_visible(self.shadow, shadow);
		} else if shadow && self.posed.shadow_look != shadow_look {
			scene.set_material(self.shadow, Some("shadow"), self.shadow_material());
		}
		self.posed.shadow_look = shadow_look;
	}

	/// Boils the line through a windup, the tell, a step every eight frames,
	/// and stops it dead on the shriek (§4.5). Never for a player who asked
	/// for less motion.
	fn boil(&mut self, scene: &Scene, delta: f64, plight: HuskPlight) {
		let boiling = self.lively && plight.fury > 0.0 && plight.fury < 1.0;
		self.boil = if boiling { self.boil + delta } else { 0.0 };
		let step = ((self.boil * BOIL_RATE) as u32 % 3) as u8;
		if self.boiled != Some(step) {
			self.boiled = Some(step);
			scene.set_print(
				self.body,
				PrintTarget::All,
				PrintOverride {
					boil_step: Some(step),
					..PrintOverride::default()
				},
			);
		}
	}

	/// Moves on what only time swings, over a frame `delta` seconds long in
	/// which `played` seconds of the husk's own time passed. Ice holds the
	/// body as it was, so none of this goes on while it is frozen; the parts
	/// themselves are pinned where the ice lands.
	fn pass(&mut self, mood: HuskMood, delta: f64, played: f64) {
		approach(
			&mut self.tuck,
			f64::from(u8::from(self.leaping)),
			14.0,
			delta,
		);
		let bolt = self.vessel.bolt_speed();
		let target = if bolt <= 0.0 {
			0.0
		} else {
			(mood.speed / bolt).clamp(0.0, 1.0)
		};
		approach(&mut self.effort, target, 8.0, delta);
		self.stride += played * (2.2 + 9.0 * self.effort);
		// The wingbeat's pace changes with its effort; its place in the beat
		// is wound on, so a change of pace never skips a beat.
		let beats =
			(2.6 + 2.4 * self.effort + 4.0 * self.reaction.flail().abs()).min(WING_MOST_BEATS);
		self.beat = (self.beat + played * beats).rem_euclid(1.0);
	}

	/// Sends the parts' offsets for this frame. A body free to move has
	/// them eased; the frame the ice lands pins every pivot at once, with
	/// no easing, so the host stops the interpolation it was told to do
	/// where the ice caught it instead of gliding on to the offsets'
	/// target for up to a tenth of a second after. While the ice holds,
	/// nothing more is sent: the pose it pinned is the pose drawn.
	fn pin_or_pose(&mut self, scene: &Scene, carriage: &Carriage, delta: f64, frozen: bool) {
		if frozen {
			if !self.frozen {
				self.frozen = true;
				let carriage = self.carriage;
				self.pose_parts(scene, &carriage, 0.0, true);
			}
		} else {
			self.frozen = false;
			self.pose_parts(scene, carriage, delta, false);
		}
	}

	/// Sends the limbs' swings, the head's gaze and the face that changed,
	/// for the host to ease to over `delta`, or, when `pin`, sends every
	/// pivot at once with no easing: the pose the ice caught is the pose
	/// that is held, and the host's interpolation is stopped where it
	/// stands.
	fn pose_parts(&mut self, scene: &Scene, carriage: &Carriage, delta: f64, pin: bool) {
		let Some(build) = self.gait.build() else {
			return;
		};
		let seconds = if pin {
			0.0
		} else {
			delta.clamp(0.0, 0.1) as f32
		};
		let expression = self.expression;
		for (slot, limb) in build.limbs.iter().take(MAX_LIMBS).enumerate() {
			let (swing, spread) = carriage.limbs[slot];
			// A struggling body flails each limb against the one across from
			// it.
			let swing = (swing + expression.flail * limb.side).clamp(-LIMB_MOST, LIMB_MOST);
			let spread = spread + 0.5 * expression.flail.abs() * limb.side;
			let rotation = multiply(
				axis_angle([1.0, 0.0, 0.0], swing),
				axis_angle([0.0, 0.0, 1.0], spread),
			);
			let key = quantize(rotation);
			if pin || self.posed.limbs[slot] != key {
				self.posed.limbs[slot] = key;
				scene.set_part_offset(self.body, limb.part, turn(rotation), seconds);
			}
		}
		let right = carriage.look.0 + expression.head.0;
		let down = carriage.look.1 + expression.head.1;
		// A long neck takes the tip and the head the turn; otherwise the
		// head takes both. The neck, the head and the ears each answer the
		// body a little later: the secondary motion is added here, beyond
		// the gaze.
		let (head, neck) = match build.neck {
			Some(_) => {
				(
					multiply(
						axis_angle([0.0, 1.0, 0.0], -right),
						axis_angle([1.0, 0.0, 0.0], carriage.head_nod),
					),
					axis_angle([1.0, 0.0, 0.0], down + carriage.neck_lag),
				)
			}
			None => {
				(
					multiply(
						axis_angle([0.0, 1.0, 0.0], -right),
						axis_angle([1.0, 0.0, 0.0], down + carriage.head_nod),
					),
					IDENTITY,
				)
			}
		};
		let key = quantize(head);
		if pin || self.posed.head != key {
			self.posed.head = key;
			scene.set_part_offset(self.body, build.head, turn(head), seconds);
		}
		if let Some(part) = build.neck {
			let key = quantize(neck);
			if pin || self.posed.neck != key {
				self.posed.neck = key;
				scene.set_part_offset(self.body, part, turn(neck), seconds);
			}
		}
		self.pose_face(scene, seconds, pin);
	}

	/// Sends the jaw, the eyes, the brows, the tail and the wings that
	/// changed, as [`pose_parts`](Self::pose_parts) does the limbs.
	fn pose_face(&mut self, scene: &Scene, seconds: f32, pin: bool) {
		let Some(features) = features(self.vessel) else {
			return;
		};
		let expression = self.expression;
		let half_height = self.vessel.half_height();
		let (width, height) = expression.eyes;
		// A band of eyes only ever grows or shrinks in height.
		let band = [(1, "eyes", 1.0)];
		let pair = [(1, "eye_l", width), (2, "eye_r", width)];
		let eyes = if features.band {
			band.as_slice()
		} else {
			pair.as_slice()
		};
		let mut offsets = Vec::with_capacity(FACE_PARTS);
		// The jaw drops about its hinge: a turn about x takes its tip, ahead
		// of the hinge, down.
		offsets.push((0, "jaw", turn(axis_angle([1.0, 0.0, 0.0], expression.jaw))));
		for &(slot, part, width) in eyes {
			offsets.push((
				slot,
				part,
				Transform {
					translation: [0.0; 3],
					rotation: IDENTITY,
					scale: [width as f32, height as f32, 1.0],
				},
			));
		}
		// Each brow rolls in the face's plane: the left one's inner end is
		// toward −x, which a turn about z the other way lifts.
		for (slot, part, side) in [(3, "brow_l", 1.0), (4, "brow_r", -1.0)] {
			offsets.push((
				slot,
				part,
				Transform {
					translation: [0.0, (expression.brow_lift * half_height) as f32, 0.0],
					rotation: axis_angle([0.0, 0.0, 1.0], -side * expression.brow_tilt),
					scale: [1.0; 3],
				},
			));
		}
		if features.tail {
			offsets.push((
				5,
				"tail",
				turn(axis_angle([0.0, 1.0, 0.0], expression.tail)),
			));
		}
		if features.wings {
			// Each wing rises away from the body on its own side, and folds
			// back over the upstroke.
			for (slot, part, side) in [(6, "wing_l", 1.0), (7, "wing_r", -1.0)] {
				let rotation = multiply(
					axis_angle([0.0, 1.0, 0.0], side * expression.wing_fold),
					axis_angle([0.0, 0.0, 1.0], side * expression.wings),
				);
				offsets.push((slot, part, turn(rotation)));
			}
		}
		if features.ears {
			for (slot, part) in [(8, "ear_l"), (9, "ear_r")] {
				offsets.push((
					slot,
					part,
					turn(axis_angle([1.0, 0.0, 0.0], expression.ears)),
				));
			}
		}
		for (slot, part, offset) in offsets {
			let key = quantize_transform(&offset);
			let sent = &mut self.posed.face[slot];
			if pin || *sent != key {
				*sent = key;
				scene.set_part_offset(self.body, part, offset, seconds);
			}
		}
	}

	/// Keeps the model's shadow flat on the surface `ground` metres below the
	/// hunt's origin, wherever the body above it is: a husk `centre` metres
	/// up, drawn `size` times its model. The shadow hangs from the root, so
	/// the lift's tip, twist and squash never reach it; it grows larger and
	/// fainter as the body rises off it. Answers whether it is drawn.
	fn pin_shadow(&mut self, scene: &Scene, ground: f64, centre: f32, size: f64) -> bool {
		if size <= 1e-6 {
			return false;
		}
		let feet = self.vessel.half_height();
		// The shadow's patch lies `feet` below the model's origin, a little
		// clear of it so it is not lost in the surface. The root-local place
		// its origin must take to put the patch on the ground.
		let down = (ground - f64::from(centre)) / size;
		let above = (-(down + feet)).max(0.0) * size;
		let risen = (above / SHADOW_FADE_HEIGHT).min(1.0);
		self.shadow_fade = SHADOW_CONTACT - (SHADOW_CONTACT - SHADOW_FAINTEST) * risen;
		let grow = SHADOW_TIGHTEST + (SHADOW_WIDEST - SHADOW_TIGHTEST) * risen;
		let place = Transform {
			translation: [0.0, (down + feet) as f32, 0.0],
			rotation: IDENTITY,
			scale: [grow as f32, 1.0, grow as f32],
		};
		self.shadow_placed = place;
		let key = quantize_transform(&place);
		if self.posed.shadow != Some(key) {
			self.posed.shadow = Some(key);
			// The surface under a husk changes at once, never in between.
			scene.set_transform(self.shadow, place);
		}
		true
	}

	/// Works out the face and loose parts for a body carried as `carriage`,
	/// facing `heading` (a yaw, in radians), `mood` and its plight having
	/// been stepped, over `played` seconds of its own time.
	fn express(&mut self, carriage: &Carriage, heading: f64, mood: HuskMood, played: f64) {
		let reaction = &self.reaction;
		let lively = self.lively;
		let jaw = if lively {
			mood.gape.max(reaction.gape())
		} else {
			// Its scream, without the chatter of its teeth.
			mood.gape.max(reaction.scream())
		};
		// A calm husk does not tremble: the shiver grows with its fear.
		let shaken = (reaction.fear() + reaction.death()).min(1.0);
		// The head is thrown back further than the body, and a bird holds
		// its head level against the pitch of its wingbeat.
		let head = if lively {
			let steady = if self.vessel.gait() == Gait::Air {
				-WING_PITCH * 0.6 * (std::f64::consts::TAU * self.beat).sin()
			} else {
				0.0
			};
			(
				(reaction.shiver() * shaken).clamp(-HEAD_TURN_MOST, HEAD_TURN_MOST),
				(-0.7 * reaction.head_back() + steady).clamp(-HEAD_TIP_MOST, HEAD_TIP_MOST),
			)
		} else {
			(0.0, 0.0)
		};
		let flail = if lively { reaction.flail() } else { 0.0 };
		// The tail follows the body's heading on a spring, so it swings out
		// behind a turn and settles after it, and sways with each step.
		let wound = match self.heading {
			Some(before) if wrap_angle(heading - before).abs() < TAIL_TELEPORT => {
				before + wrap_angle(heading - before)
			}
			_ => {
				self.tail.settle(heading);
				heading
			}
		};
		self.heading = Some(wound);
		let waddle = self.gait.build().map_or(0.0, |build| build.motion.shift);
		let wag = if waddle > 0.0 {
			carriage.roll / waddle * TAIL_WAG
		} else {
			0.0
		};
		let tail = if lively {
			let swung = self.tail.step(wound + wag + 0.5 * flail, played);
			(swung - wound).clamp(-TAIL_MOST, TAIL_MOST)
		} else {
			self.tail.settle(wound);
			0.0
		};
		// The wings beat as the body rises and falls: down as it lifts, and
		// folded back as they come up. A leap tucks them and a landing
		// reaches with them.
		let (wings, wing_fold) = if lively {
			let stroke = (std::f64::consts::TAU * self.beat).sin();
			let middle = f64::midpoint(WING_HIGHEST, WING_LOWEST);
			let swing = 0.5 * (WING_HIGHEST - WING_LOWEST);
			let (tuck, reach) = self.wing_transition();
			(
				(middle - swing * stroke + 0.16 * tuck - 0.12 * reach)
					.clamp(WING_LOWEST, WING_HIGHEST),
				(0.16 * (-stroke).max(0.0) + 0.35 * tuck - 0.10 * reach).clamp(0.0, 0.45),
			)
		} else {
			(0.0, 0.0)
		};
		self.expression = Expression {
			jaw: JAW_DROP * jaw.clamp(0.0, 1.0),
			eyes: (reaction.eye_width(), reaction.eye_height()),
			brow_tilt: reaction.brow_tilt().clamp(-BROW_MOST, BROW_MOST),
			brow_lift: reaction.brow_lift(),
			head,
			tail,
			wings,
			wing_fold,
			ears: carriage.ears,
			flail,
		};
	}

	/// How far the wings are tucked at the top of a flight and reaching for
	/// its landing, from the rules' state.
	fn wing_transition(&self) -> (f64, f64) {
		let Some(pose) = self.pose else {
			return (0.0, 0.0);
		};
		if let Some(locomotion) = pose.locomotion
			&& locomotion.state == HuskMotionState::Air
		{
			let fraction = locomotion.state_fraction.clamp(0.0, 1.0);
			let tuck = smooth((fraction / 0.25).min(1.0))
				* (1.0 - smooth(((fraction - 0.55) / 0.25).clamp(0.0, 1.0)));
			let reach = smooth(((fraction - 0.6) / 0.4).clamp(0.0, 1.0));
			return (tuck, reach);
		}
		(if pose.leaping { 0.8 } else { 0.0 }, 0.0)
	}

	/// Removes the husk from the scene.
	pub fn remove(&self, scene: &Scene) {
		scene.remove(self.root);
	}
}

/// Moves `value` towards `target` at `rate` a second, over `delta` seconds.
fn approach(value: &mut f64, target: f64, rate: f64, delta: f64) {
	*value += (target - *value) * (1.0 - (-rate * delta).exp());
}

/// The turn about the scene's vertical that faces a husk along `heading`,
/// a bearing in the hunt's space (radians to the right of straight ahead).
///
/// The models face +Z, as glTF's do. A heading of `h` faces the hunt's
/// `(sin h, 0, cos h)`, which is the scene's `(sin h, 0, −cos h)`, and a
/// right-handed turn of `π − h` about +Y takes +Z there. So a husk coming
/// straight at the player (a heading of π) needs no turn at all.
pub fn heading_yaw(heading: f64) -> f32 {
	wrap_angle(std::f64::consts::PI - heading) as f32
}

/// The part offsets a rig last sent, in the steps [`quantize`] takes them
/// to: a limb, the head or the shadow is sent again only when it moved by
/// more than a step.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Posed {
	limbs: [[i32; 4]; MAX_LIMBS],
	head: [i32; 4],
	neck: [i32; 4],
	/// The face and loose parts: the jaw, the eyes (or their band), the
	/// brows, the tail, the wings and the ears, in that order.
	face: [[i32; 10]; FACE_PARTS],
	shadow: Option<[i32; 10]>,
	shadow_look: i32,
}

impl Default for Posed {
	/// Every pivot at rest, as the model has it: nothing needs sending.
	fn default() -> Self {
		let rest = quantize(IDENTITY);
		Self {
			limbs: [rest; MAX_LIMBS],
			head: rest,
			neck: rest,
			face: [quantize_transform(&Transform::IDENTITY); FACE_PARTS],
			shadow: None,
			shadow_look: -1,
		}
	}
}

/// A turn, in steps of about a twentieth of a degree.
fn quantize(rotation: [f32; 4]) -> [i32; 4] {
	rotation.map(|value| (value * 2000.0).round() as i32)
}

/// A whole offset, in steps of half a millimetre, a twentieth of a degree
/// and a thousandth of its size.
fn quantize_transform(transform: &Transform) -> [i32; 10] {
	let mut key = [0; 10];
	for (slot, value) in key.iter_mut().zip(
		transform
			.translation
			.iter()
			.chain(&transform.rotation)
			.chain(&transform.scale),
	) {
		*slot = (value * 2000.0).round() as i32;
	}
	key
}

/// A part turned by `rotation` about its own pivot, and moved no further.
const fn turn(rotation: [f32; 4]) -> Transform {
	Transform {
		translation: [0.0; 3],
		rotation,
		scale: [1.0; 3],
	}
}

/// The body's rise, lean, twist and squash, turned about its feet. `blot` is
/// how much of its height stands out of the floor: it grows straight up, so
/// it spreads nothing, as a squash does.
fn sway(
	lift: f64,
	feet: f64,
	lean_x: f64,
	lean_z: f64,
	twist: f64,
	squash: f64,
	blot: f64,
) -> Transform {
	let lean = lean_x.hypot(lean_z);
	// Tipping the top towards (x, z) is a turn about up × (x, z).
	let (axis, angle) = if lean > 1e-5 {
		([lean_z / lean, 0.0, -lean_x / lean], lean)
	} else {
		([1.0, 0.0, 0.0], 0.0)
	};
	let tip = axis_angle(axis, angle);
	let turn = axis_angle([0.0, 1.0, 0.0], twist);
	let rotation = multiply(tip, turn);
	// The feet, `feet` below the origin, stay put: the origin moves to
	// R·S·(0, feet, 0) above them.
	let up = super::camera::rotate(rotation, [0.0, (feet * squash * blot) as f32, 0.0]);
	let spread = 1.0 / squash.sqrt();
	Transform {
		translation: [up[0], up[1] - feet as f32 + lift as f32, up[2]],
		rotation,
		scale: [spread as f32, (squash * blot) as f32, spread as f32],
	}
}

/// Where a model's own point ends up under `transform`: scaled, turned,
/// then moved, as the host applies it. Kept for the tests that probe the
/// pose the host is drawing.
#[cfg(test)]
fn mapped(transform: &Transform, point: [f32; 3]) -> [f32; 3] {
	let scaled = [0, 1, 2].map(|axis| point[axis] * transform.scale[axis]);
	let turned = super::camera::rotate(transform.rotation, scaled);
	[0, 1, 2].map(|axis| turned[axis] + transform.translation[axis])
}

fn axis_angle(axis: [f64; 3], angle: f64) -> [f32; 4] {
	let (sin, cos) = (angle * 0.5).sin_cos();
	[
		(axis[0] * sin) as f32,
		(axis[1] * sin) as f32,
		(axis[2] * sin) as f32,
		cos as f32,
	]
}

fn multiply(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
	let [ax, ay, az, aw] = a;
	let [bx, by, bz, bw] = b;
	[
		aw * bx + ax * bw + ay * bz - az * by,
		aw * by - ax * bz + ay * bw + az * bx,
		aw * bz + ax * by - ay * bx + az * bw,
		aw * bw - ax * bx - ay * by - az * bz,
	]
}

/// The way `heading` points, for the tests.
#[cfg(test)]
fn facing(rotation: [f32; 4]) -> [f32; 3] {
	super::camera::rotate(rotation, [0.0, 0.0, -1.0])
}

#[cfg(test)]
mod tests {
	use reapers_rules::market_listings;

	use super::*;
	use crate::render::model;

	#[test]
	fn every_vessel_has_a_model_with_its_traits_and_shadow() {
		for nft in market_listings() {
			let names = model::node_names(&husk_model(nft.collection.vessel()));
			if nft.collection.vessel().gait() != Gait::Air
				&& nft.collection.vessel() != Vessel::ReliquaryStack
			{
				assert!(names.contains(&"shadow".to_owned()), "{:?}", nft.collection);
			}
		}
	}

	#[test]
	fn a_husk_is_hidden_until_placed_and_then_sends_only_changes() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(40));
		let nft = market_listings()[0];
		let mut rig = HuskRig::spawn(&scene, nft.collection.vessel(), &nft);
		let ops = scene.take_ops();
		assert!(
			ops.iter()
				.any(|op| matches!(op, Op::SetVisible { visible: false, .. }))
		);
		let pose = HuskPose::new(
			nft.collection.vessel(),
			reapers_rules::Vec3::new(0.0, 0.0, -2.0),
			std::f64::consts::PI,
		);
		rig.place(&pose);
		rig.animate(
			&scene,
			1.0 / 30.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		let first = scene.take_ops();
		assert!(
			first
				.iter()
				.any(|op| matches!(op, Op::SetVisible { visible: true, .. }))
		);
		for _ in 0..90 {
			rig.animate(
				&scene,
				1.0 / 30.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
		}
		scene.take_ops();
		rig.animate(
			&scene,
			1.0 / 30.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		assert!(
			scene
				.take_ops()
				.iter()
				.all(|op| !matches!(op, Op::SetMaterial { .. } | Op::SetPrint { .. })),
			"a husk at rest restyles nothing"
		);
		rig.print();
		rig.animate(
			&scene,
			1.0 / 30.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		assert!(
			scene
				.take_ops()
				.iter()
				.any(|op| matches!(op, Op::SetPrint { .. }))
		);
	}

	#[test]
	fn a_blow_prints_the_husk_four_frames_and_stops_it_three_or_five() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(41));
		let nft = market_listings()[0];
		for fps in [60.0, 120.0] {
			for (frames, stopped) in [(3, 3), (5, 5)] {
				let mut rig = HuskRig::spawn(&scene, nft.collection.vessel(), &nft);
				rig.place(&HuskPose::new(
					nft.collection.vessel(),
					reapers_rules::Vec3::new(0.0, 0.0, -2.0),
					std::f64::consts::PI,
				));
				let step = |rig: &mut HuskRig| {
					rig.animate(
						&scene,
						1.0 / fps,
						HuskMood::default(),
						HuskPlight::default(),
					);
				};
				step(&mut rig);
				rig.reaction.hit(0.0, 1.0, 1.0, false);
				rig.print();
				rig.stop(frames);
				let mut printed = 0;
				let mut held = 0;
				for _ in 0..(fps as usize / 4) {
					// The reaction to the blow is what a stop holds still.
					let before = format!("{:?}", rig.reaction);
					step(&mut rig);
					printed += usize::from(rig.print.is_some());
					held += usize::from(format!("{:?}", rig.reaction) == before);
				}
				let per = fps as usize / 60;
				assert_eq!(printed, 4 * per, "{fps} fps: four sixtieths in ink");
				assert_eq!(held, stopped * per, "{fps} fps: held {frames} frames");
			}
		}
		let _ = scene.take_ops();
	}

	/// A blow prints the husk over-inked: each band a step deeper, its line
	/// pressed, its eyes and seals their own, and never lost against a dark
	/// room. Shot after shot at the pistol's fastest
	/// it prints at most three times a second, and never for a player who
	/// asks for less motion.
	#[test]
	fn a_print_is_a_step_deeper_at_most_three_times_a_second_and_none_with_less_motion() {
		use crate::ink::Family;
		use crate::render::print::Inking;
		use crate::render::print::Own;
		use crate::render::print::Surface;

		let scene = Scene::new(leptoskit::scene3d::SceneId(43));
		let nft = market_listings()[0];
		let spawned = || {
			let mut rig = HuskRig::spawn(&scene, nft.collection.vessel(), &nft);
			rig.place(&HuskPose::new(
				nft.collection.vessel(),
				reapers_rules::Vec3::new(0.0, 0.0, -2.0),
				std::f64::consts::PI,
			));
			rig
		};
		let step = |rig: &mut HuskRig| {
			rig.animate(
				&scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
		};
		let mut rig = spawned();
		step(&mut rig);
		let calm = Inking::Husk(rig.inking());
		rig.print();
		let struck = Inking::Husk(rig.inking());
		for (surface, name) in [
			(Surface::Own(Own::Body), "body"),
			(Surface::Own(Own::Trim), "trim"),
			(Surface::Own(Own::Detail), "detail"),
		] {
			let before = calm.printed(surface).unwrap();
			let printed = struck.printed(surface).unwrap();
			assert_eq!(printed.lit, before.shade, "{name}");
			assert_eq!(printed.shade, before.deep, "{name}");
			assert_eq!(printed.deep, before.deep, "{name}");
			assert!(!printed.flat, "{name}: still banded");
			assert!(printed.hatch > 0.0, "{name}: still hatched");
			assert!(!printed.rim, "{name}: no rim");
			assert_eq!(printed.specular, 0.0, "{name}: no glow");
			assert!(printed.line > before.line, "{name}: its line is pressed");
		}
		assert_eq!(
			struck.printed(Surface::Family(Family::Accent)).unwrap().lit,
			crate::ink::PAPER,
			"its eyes keep their own light"
		);
		// The pistol fires every 18 ticks: every other shot prints.
		for (every, prints) in [(18, [0, 36, 72, 108]), (21, [0, 21, 42, 63])] {
			let mut rig = spawned();
			let mut began = Vec::new();
			for frame in 0..=prints[3] {
				if frame % every == 0 {
					rig.print();
					if rig.since_print == 0.0 {
						began.push(frame);
					}
				}
				step(&mut rig);
			}
			assert_eq!(began, prints, "a shot every {every} frames");
		}
		crate::platform::set_reduced_motion(true);
		let mut steady = spawned();
		steady.print();
		let printed = steady.print.is_some();
		crate::platform::set_reduced_motion(false);
		assert!(!printed, "with less motion the husk keeps its colours");
		let _ = scene.take_ops();
	}

	/// A blow holds what the husk is doing, never where it is: one on the
	/// move goes on being carried with the rules through the hold, so it
	/// neither stands still nor pops forward when the hold ends, and its
	/// splat, pinned where the rules put it, stays on it.
	#[test]
	fn a_husk_held_by_a_blow_keeps_its_place_with_the_rules() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(42));
		let nft = market_listings()[0];
		let vessel = nft.collection.vessel();
		// Metres a second: under a bolting husk's 3.2.
		let speed = 3.0;
		for fps in [60.0, 120.0] {
			let mut rig = HuskRig::spawn(&scene, vessel, &nft);
			let place = |rig: &mut HuskRig, x: f64| {
				rig.place(&HuskPose::new(
					vessel,
					reapers_rules::Vec3::new(x, 0.0, -2.0),
					std::f64::consts::PI,
				));
			};
			let mut x = 0.0;
			place(&mut rig, x);
			let mut drawn = Vec::new();
			let mut behind: f64 = 0.0;
			let per_tick = fps / 60.0;
			for frame in 0..(24.0 * per_tick) as usize {
				// The rules move the husk once a tick.
				if frame % per_tick as usize == 0 {
					x += speed / 60.0;
					place(&mut rig, x);
				}
				if frame == (8.0 * per_tick) as usize {
					rig.print();
					rig.stop(5);
				}
				rig.animate(
					&scene,
					1.0 / fps,
					HuskMood::default(),
					HuskPlight::default(),
				);
				let at = f64::from(rig.drawn_place().0[0]);
				behind = behind.max(x - at);
				drawn.push(at);
			}
			let steps: Vec<f64> = drawn.windows(2).map(|pair| pair[1] - pair[0]).collect();
			let normal = speed / fps;
			let biggest = steps.iter().copied().fold(0.0, f64::max);
			let least = steps.iter().copied().fold(f64::MAX, f64::min);
			assert!(
				biggest < 1.5 * normal,
				"{fps} fps: the husk pops {biggest} m in one frame: {steps:.3?}"
			);
			assert!(
				least > 0.5 * normal,
				"{fps} fps: the husk stands still: {steps:.3?}"
			);
			assert!(
				behind <= speed / 60.0 + 1.0e-6,
				"{fps} fps: the husk trails the rules by {behind} m"
			);
		}
		let _ = scene.take_ops();
	}

	#[test]
	fn a_husk_prints_at_most_three_times_a_second() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(42));
		let nft = market_listings()[0];
		for fps in [60.0, 120.0] {
			let mut rig = HuskRig::spawn(&scene, nft.collection.vessel(), &nft);
			rig.place(&HuskPose::new(
				nft.collection.vessel(),
				reapers_rules::Vec3::new(0.0, 0.0, -2.0),
				std::f64::consts::PI,
			));
			// A blow on every frame for two seconds.
			let mut began = 0;
			for _ in 0..(2 * fps as usize) {
				rig.print();
				began += usize::from(rig.since_print == 0.0);
				assert!(rig.punch > 0.99, "every blow still swells it");
				rig.animate(
					&scene,
					1.0 / fps,
					HuskMood::default(),
					HuskPlight::default(),
				);
			}
			assert_eq!(began, 6, "{fps} fps: three a second");
		}
		let _ = scene.take_ops();
	}

	#[test]
	fn the_lean_turns_about_the_feet() {
		let still = sway(0.0, 0.5, 0.0, 0.0, 0.0, 1.0, 1.0);
		assert_eq!(still.translation, [0.0, 0.0, 0.0]);
		let leaning = sway(0.0, 0.5, 0.3, 0.0, 0.0, 1.0, 1.0);
		// The top tips towards +x about the feet, so the origin, half a body
		// above them, goes with it.
		assert!(leaning.translation[0] > 0.0);
		assert!(leaning.translation[1] < 0.0);
		let ahead = facing(Transform::IDENTITY.with_yaw(0.0).rotation);
		assert!((ahead[2] + 1.0).abs() < 1e-6);
	}

	/// A penguin of the room's size, `state` and `fraction` through it,
	/// with its middle `centre` metres from the eye over a surface at
	/// `support`.
	fn walker(
		state: reapers_rules::HuskMotionState,
		fraction: f64,
		centre: f64,
		support: f64,
	) -> HuskPose {
		HuskPose {
			scale: 0.53,
			ground: Some(support),
			leaping: state == reapers_rules::HuskMotionState::Air,
			locomotion: Some(reapers_rules::HuskLocomotion {
				state,
				state_fraction: fraction,
				support_height: support,
				next_foothold: None,
			}),
			..HuskPose::new(
				Vessel::Penguin,
				reapers_rules::Vec3::new(0.3, centre, 2.4),
				std::f64::consts::PI,
			)
		}
	}

	/// Where three separated points of the shadow's patch lie in the scene,
	/// after `rig` was placed at `pose` and animated.
	fn shadow_plane(scene: &Scene, rig: &mut HuskRig, pose: &HuskPose) -> [f32; 3] {
		rig.place(pose);
		rig.animate(
			scene,
			1.0 / 30.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		scene.take_ops();
		let root = rig.sent.expect("the husk was placed").0;
		// Three separated corners of the patch, which lies flat at the
		// model's feet, a little clear of the ground.
		let at = |x: f32, z: f32| mapped(&root, mapped(&rig.shadow_placed, [x, -0.446, z]))[1];

		[at(0.3, 0.2), at(-0.25, 0.25), at(0.05, -0.3)]
	}

	#[test]
	fn the_shadow_stays_flat_on_the_surface_under_the_husk() {
		use reapers_rules::HuskMotionState::Air;
		use reapers_rules::HuskMotionState::Crouch;

		let scene = Scene::new(leptoskit::scene3d::SceneId(41));
		let nft = market_listings()
			.into_iter()
			.find(|nft| nft.collection.vessel() == Vessel::Penguin)
			.unwrap();
		let mut rig = HuskRig::spawn(&scene, Vessel::Penguin, &nft);
		scene.take_ops();
		let size = 0.53;
		let clear = 0.004 * size;
		// High over the desk it left: every point of the patch is on the
		// desk, a little clear of it.
		let heights = shadow_plane(&scene, &mut rig, &walker(Air, 0.5, -0.2, -0.7));
		assert!(
			heights
				.iter()
				.all(|y| (*y - (-0.7 + clear as f32)).abs() < 1e-4),
			"{heights:?} over the desk"
		);
		// The clear space is its own thing: the surface offset is real, and
		// not something flatness could hide.
		assert!(clear > 1e-3, "{clear} m clear of the surface");
		// Over the edge, the surface under it is the floor, at once.
		let heights = shadow_plane(&scene, &mut rig, &walker(Air, 0.6, -0.4, -1.45));
		assert!(
			heights
				.iter()
				.all(|y| (*y - (-1.45 + clear as f32)).abs() < 1e-4),
			"{heights:?} over the floor"
		);
		// Gathered, squashed and tipped into a leap, it neither leans nor
		// sinks with the body: the lift's pitch and squash cannot reach it.
		for _ in 0..10 {
			shadow_plane(&scene, &mut rig, &walker(Crouch, 0.9, -1.25, -1.45));
		}
		let heights = shadow_plane(&scene, &mut rig, &walker(Crouch, 1.0, -1.25, -1.45));
		let lowest = heights.iter().copied().fold(f32::INFINITY, f32::min);
		let highest = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
		assert!(
			highest - lowest < 1e-4,
			"a crouched, pitched husk tilts its shadow by {} m",
			highest - lowest
		);
		assert!(
			(lowest - (-1.45 + clear as f32)).abs() < 1e-4,
			"{heights:?} over the floor"
		);
		// Its middle stays under the husk, whatever the lean did to the body.
		let root = rig.sent.expect("the husk was placed").0;
		let middle = mapped(&root, mapped(&rig.shadow_placed, [0.0, -0.446, 0.0]));
		assert!((middle[0] - root.translation[0]).abs() < 1e-4);
		assert!((middle[2] - root.translation[2]).abs() < 1e-4);
	}

	/// A grid walker of `vessel` at the bottom of the hunt's floor, its
	/// middle `dip` metres under the neutral half height, held `fraction`
	/// through `state`.
	fn grid_pose(vessel: Vessel, state: HuskMotionState, fraction: f64, dip: f64) -> HuskPose {
		let support = -1.45;
		let profile = vessel.locomotion();
		let scale = profile.body_height / (2.0 * vessel.half_height());
		HuskPose {
			scale,
			ground: Some(support),
			leaping: matches!(
				state,
				HuskMotionState::Crouch
					| HuskMotionState::Air
					| HuskMotionState::Land
					| HuskMotionState::Recover
			),
			locomotion: Some(reapers_rules::HuskLocomotion {
				state,
				state_fraction: fraction,
				support_height: support,
				next_foothold: None,
			}),
			..HuskPose::new(
				vessel,
				Vec3::new(0.3, support + profile.half_height() - dip, 2.4),
				std::f64::consts::PI,
			)
		}
	}

	/// Where the model's own sole point is drawn, in the hunt's frame.
	fn sole_height(rig: &HuskRig) -> f64 {
		let (root, lift, _) = rig.sent.expect("the husk was placed");
		let sole = mapped(
			&root,
			mapped(&lift, [0.0, -(rig.vessel.half_height() as f32), 0.0]),
		);
		f64::from(sole[1] - rig.origin()[1])
	}

	#[test]
	fn a_gathering_or_landing_body_keeps_its_sole_on_the_real_support() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(63));
		for vessel in [Vessel::Ape, Vessel::Llama, Vessel::Penguin, Vessel::Robot] {
			let mut rig = rig_of(&scene, vessel);
			scene.take_ops();
			let half = vessel.locomotion().half_height();
			for (state, fraction, dip) in [
				(HuskMotionState::Crouch, 0.5, 0.15 * half),
				(HuskMotionState::Crouch, 0.9, 0.04 * half),
				(HuskMotionState::Land, 0.05, 0.11),
				(HuskMotionState::Land, 0.6, 0.04),
			] {
				let pose = grid_pose(vessel, state, fraction, dip);
				rig.place(&pose);
				rig.animate(
					&scene,
					1.0 / 60.0,
					HuskMood::default(),
					HuskPlight::default(),
				);
				let (root, ..) = rig.sent.expect("the husk was placed");
				assert!(
					(f64::from(root.translation[1]) - pose.position.y).abs() < 1e-5,
					"{vessel:?} {state:?}: the rules' place moved"
				);
				let sole = sole_height(&rig);
				assert!(
					(sole + 1.45).abs() < 2e-3,
					"{vessel:?} {state:?}: the sole is {sole} m from the support"
				);
				// The shadow stays on the surface under the rules' place,
				// whatever contact compression does above it.
				let shadow =
					(-1.45 - f64::from(root.translation[1])) / pose.scale + vessel.half_height();
				assert!(
					(f64::from(rig.shadow_placed.translation[1]) - shadow).abs() < 1e-4,
					"{vessel:?} {state:?}: the shadow moved off the support"
				);
			}
			scene.take_ops();
		}
	}

	#[test]
	fn a_higher_landing_compresses_more_and_still_stands_on_the_floor() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(64));
		let vessel = Vessel::Penguin;
		let land = |dip: f64| {
			let mut rig = rig_of(&scene, vessel);
			let pose = grid_pose(vessel, HuskMotionState::Land, 0.05, dip);
			rig.place(&pose);
			rig.animate(
				&scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			let (root, lift, _) = rig.sent.expect("the husk was placed");
			(
				sole_height(&rig),
				f64::from(lift.scale[1]),
				f64::from(root.translation[1]),
				dip,
			)
		};
		let low = land(0.03);
		let high = land(0.11);
		assert!(
			high.1 < low.1,
			"a high landing does not compress more: {} against {}",
			high.1,
			low.1
		);
		for (sole, ..) in [low, high] {
			assert!(
				(sole + 1.45).abs() < 2e-3,
				"the sole leaves the floor: {sole}"
			);
		}
		assert!(
			(low.2 - high.2 - (high.3 - low.3)).abs() < 1e-5,
			"the rules' centre was moved"
		);
	}

	#[test]
	fn contact_compression_holds_still_for_less_motion_and_leaves_air_and_wall_alone() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(65));
		let vessel = Vessel::Llama;
		let mut rig = rig_of(&scene, vessel);
		// In the air the rules' arc is the pose, and on a wall the planted
		// sole is the contact: neither is grounded.
		let air = grid_pose(vessel, HuskMotionState::Air, 0.5, 0.5);
		rig.place(&air);
		assert_eq!(rig.contact(), (1.0, 0.0));
		let mut walled = grid_pose(vessel, HuskMotionState::Crouch, 0.9, 0.1);
		walled.wall = Some(reapers_rules::WallContact {
			point: Vec3::new(0.3, -1.0, 2.6),
			normal: Vec3::new(0.0, 0.0, -1.0),
			height: 0.2,
		});
		rig.place(&walled);
		assert_eq!(rig.contact(), (1.0, 0.0));

		// A player who asked for less motion still gets the compression the
		// rules asked for, and its sole stays on the floor, but no head or
		// ear follow-through is added.
		crate::platform::set_reduced_motion(true);
		let land = grid_pose(vessel, HuskMotionState::Land, 0.2, 0.12);
		for _ in 0..8 {
			rig.place(&land);
			rig.animate(
				&scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
		}
		crate::platform::set_reduced_motion(false);
		let sole = sole_height(&rig);
		assert!(
			(sole + 1.45).abs() < 2e-3,
			"the sole leaves the floor: {sole}"
		);
		assert_eq!(rig.carriage.head_nod, 0.0);
		assert_eq!(rig.carriage.neck_lag, 0.0);
		assert_eq!(rig.carriage.ears, 0.0);
	}

	#[test]
	fn a_frozen_husk_holds_its_limbs_and_gaze_until_it_thaws() {
		use reapers_rules::HuskLocomotion;
		use reapers_rules::Vec3;

		let scene = Scene::new(leptoskit::scene3d::SceneId(43));
		let nft = market_listings()
			.into_iter()
			.find(|nft| nft.collection.vessel() == Vessel::Llama)
			.unwrap();
		let mut rig = HuskRig::spawn(&scene, Vessel::Llama, &nft);
		scene.take_ops();
		let scale = Vessel::Llama.locomotion().body_height / (2.0 * Vessel::Llama.half_height());
		let walking = |z: f64| {
			HuskPose {
				scale,
				ground: Some(-1.45),
				locomotion: Some(HuskLocomotion {
					state: reapers_rules::HuskMotionState::Walk,
					state_fraction: 0.0,
					support_height: -1.45,
					next_foothold: Some(Vec3::new(0.9, -1.0, 3.2)),
				}),
				..HuskPose::new(Vessel::Llama, Vec3::new(0.0, -1.2, z), std::f64::consts::PI)
			}
		};
		let mut z = 2.2;
		let (mut moved_limbs, mut moved_gaze, mut eased) = (false, false, false);
		for _ in 0..45 {
			z += 0.02;
			let pose = walking(z);
			rig.place(&pose);
			rig.animate(
				&scene,
				1.0 / 30.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			for op in scene.take_ops() {
				if let Op::SetPartOffset { part, seconds, .. } = op {
					let gait = part.starts_with("leg_") || part.starts_with("arm_");
					let gaze = part == "head" || part == "neck";

					moved_limbs |= gait;
					moved_gaze |= gaze;
					eased |= (gait || gaze) && seconds > 0.0;
				}
			}
		}
		assert!(moved_limbs && moved_gaze, "the llama walks and looks");
		assert!(eased, "the host was easing the offsets when the ice came");

		let frozen = HuskMood {
			frozen: true,
			..HuskMood::default()
		};
		let ice = HuskPlight {
			frozen: true,
			..HuskPlight::default()
		};
		let held = walking(z);
		for frame in 0..60 {
			rig.place(&held);
			rig.animate(&scene, 1.0 / 30.0, frozen, ice);
			let ops = scene.take_ops();
			if frame == 0 {
				// The frame the ice lands pins every pivot at once: no
				// easing, so the host stops the interpolation it was told
				// to do instead of gliding on to the offsets' target.
				assert!(
					ops.iter()
						.any(|op| matches!(op, Op::SetPartOffset { seconds: 0.0, .. })),
					"the ice did not pin the pose it caught"
				);
				assert!(
					!ops.iter().any(
						|op| matches!(op, Op::SetPartOffset { seconds, .. } if *seconds > 0.0)
					),
					"the frame the ice lands still eases a limb or the gaze"
				);
			} else {
				assert!(
					!ops.iter().any(|op| matches!(op, Op::SetPartOffset { .. })),
					"frame {frame} moved a limb or the gaze while frozen"
				);
			}
		}
		let mut resumed = false;
		for _ in 0..20 {
			rig.place(&held);
			rig.animate(
				&scene,
				1.0 / 30.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			resumed |= scene
				.take_ops()
				.iter()
				.any(|op| matches!(op, Op::SetPartOffset { .. }));
		}
		assert!(resumed, "the gait resumes once the ice thaws");
	}

	/// The host's own scene, `leptoskit_3d`'s retained world, driven by the
	/// very ops the rig sends: the pose the player is shown, not the ops
	/// that ask for it. It needs no GPU, only the models.
	#[cfg(not(target_arch = "wasm32"))]
	mod host {
		use std::sync::Arc;

		use leptoskit_3d::Asset;
		use leptoskit_3d::Event;
		use leptoskit_3d::Op;
		use leptoskit_3d::RequestId;
		use leptoskit_3d::World;

		/// One host display frame, as the display link drives the scene:
		/// the guest ticks at thirty, the display draws at sixty, so an
		/// eased offset the guest sends is still on its way when the next
		/// guest frame arrives.
		pub const DISPLAY: f32 = 1.0 / 60.0;

		pub struct Host {
			world: World,
		}

		impl Host {
			/// A host that has taken in everything `scene` queued so far,
			/// loading every model it asked for from the app's assets.
			pub fn new(scene: &leptoskit::scene3d::client::Scene) -> Self {
				let mut host = Self {
					world: World::new(),
				};

				host.take(scene);
				host.world.advance(0.0);
				host
			}

			/// Takes the ops `scene` queued into the world.
			pub fn take(&mut self, scene: &leptoskit::scene3d::client::Scene) {
				self.apply(scene.take_ops());
			}

			/// Applies ops to the world, loading every model they ask for
			/// from the app's assets.
			pub fn apply(&mut self, ops: impl IntoIterator<Item = Op>) {
				self.world.apply(ops);

				for (asset, path) in self.world.take_loads() {
					let file = format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"));
					let bytes =
						std::fs::read(&file).unwrap_or_else(|error| panic!("{file}: {error}"));

					self.world
						.asset_loaded(asset, Ok(Arc::new(Asset::from_slice(&bytes).unwrap())));
				}
			}

			/// One display frame of the host's own clock.
			pub fn display(&mut self) {
				self.world.advance(DISPLAY);
			}

			/// Where one ray, cast from `origin` along `direction` in the
			/// world, meets the husk: the part that was hit and the point
			/// in the world.
			pub fn ray(
				&mut self,
				origin: [f32; 3],
				direction: [f32; 3],
			) -> Vec<(String, [f32; 3])> {
				self.world.apply([Op::Raycast {
					request: RequestId(1),
					origin,
					direction,
					max_distance: 100.0,
				}]);

				self.world
					.take_events()
					.into_iter()
					.filter_map(|event| {
						match event {
							Event::RaycastHits { hits, .. } => Some(hits),
							_ => None,
						}
					})
					.flatten()
					.map(|hit| (hit.part, hit.point))
					.collect()
			}
		}
	}

	/// Where a point of the world lies in the body's own frame, under the
	/// transforms the rig last placed it by. Whatever the body as a whole
	/// does — the root's place, the lift's lean and roll, which the ice
	/// eases in its own time — is divided out, so only a limb, a head or a
	/// neck moving can move it.
	#[cfg(not(target_arch = "wasm32"))]
	fn in_body(rig: &HuskRig, point: [f32; 3]) -> [f32; 3] {
		let (root, lift, _) = rig.sent.expect("the husk was placed");
		let back = |transform: &Transform, point: [f32; 3]| {
			let moved = [0, 1, 2].map(|axis| point[axis] - transform.translation[axis]);
			let turned = crate::render::camera::rotate(
				[
					-transform.rotation[0],
					-transform.rotation[1],
					-transform.rotation[2],
					transform.rotation[3],
				],
				moved,
			);

			[0, 1, 2].map(|axis| turned[axis] / transform.scale[axis])
		};

		back(&lift, back(&root, point))
	}

	/// The pose the host is drawing the husk in: rays held fixed in the
	/// body's own frame — cast through the transforms that place it, so the
	/// whole body coming to rest as the ice takes hold cannot slide them
	/// along its skin — and the hits they make, brought back into that same
	/// frame. Only a limb, a head or a neck moving can move them.
	#[cfg(not(target_arch = "wasm32"))]
	fn body_pose(rig: &HuskRig, host: &mut host::Host) -> Vec<(String, [f32; 3])> {
		let (root, lift, _) = rig.sent.expect("the husk was placed");
		let forward = |point: [f32; 3]| mapped(&root, mapped(&lift, point));
		let along = |way: [f32; 3]| {
			crate::render::camera::rotate(
				root.rotation,
				crate::render::camera::rotate(lift.rotation, way),
			)
		};
		let behind = [0.0, 0.0, 1.2];
		let ahead = [0.0, 0.0, -1.0];
		let mut seen = Vec::new();

		for x in [-0.3_f32, 0.0, 0.3] {
			for y in [-0.6_f32, -0.3, 0.0, 0.3, 0.6] {
				let origin = forward([behind[0] + x, behind[1] + y, behind[2]]);
				let direction = along(ahead);

				seen.extend(
					host.ray(origin, direction)
						.into_iter()
						.map(|(part, point)| (part, in_body(rig, point)))
						.filter(|(part, _)| part != "shadow"),
				);
			}
		}

		seen
	}

	/// The ice lands while the host is still easing the offsets it was
	/// given, as it does whenever the frame the art struck was a long one:
	/// the pose the player is shown holds from the first frozen frame, and
	/// the legs move again once it thaws.
	#[cfg(not(target_arch = "wasm32"))]
	#[test]
	fn the_host_holds_the_pose_it_is_drawing_when_the_ice_lands_mid_ease() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(44));
		let nft = market_listings()
			.into_iter()
			.find(|nft| nft.collection.vessel() == Vessel::Llama)
			.unwrap();
		let mut rig = HuskRig::spawn(&scene, Vessel::Llama, &nft);
		let mut host = host::Host::new(&scene);
		let guest_frame = |rig: &mut HuskRig,
		                   host: &mut host::Host,
		                   z: f64,
		                   delta: f64,
		                   mood: HuskMood,
		                   plight: HuskPlight| {
			rig.place(&llama_walking(z));
			rig.animate(&scene, delta, mood, plight);
			host.take(&scene);
			host.display();
			host.display();
		};

		// Walk, the host drawing every frame, until the stride is well
		// under way.
		let mut z = 2.2;
		let mut poses = Vec::new();
		for _ in 0..12 {
			z += 0.02;
			guest_frame(
				&mut rig,
				&mut host,
				z,
				1.0 / 30.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			poses.push(body_pose(&rig, &mut host));
		}
		assert!(
			poses.iter().any(|pose| pose != poses.first().unwrap()),
			"the llama walks"
		);

		// One long frame, as a hitch is: the offsets it sends ease over a
		// tenth of a second, which the next frames of the display are still
		// working through when the ice lands.
		z += 0.02;
		rig.place(&llama_walking(z));
		rig.animate(&scene, 0.1, HuskMood::default(), HuskPlight::default());
		let ops = scene.take_ops();

		assert!(
			ops.iter()
				.any(|op| matches!(op, Op::SetPartOffset { seconds, .. } if *seconds >= 0.1)),
			"the long frame left an ease in flight"
		);

		host.apply(ops);

		let frozen = (
			HuskMood {
				frozen: true,
				..HuskMood::default()
			},
			HuskPlight {
				frozen: true,
				..HuskPlight::default()
			},
		);
		// The first frozen frame, drawn twice by the display, is the pose
		// the ice caught: it holds exactly, and goes on holding. Then the
		// thaw lets the stride move again.
		let held = held_pose(&mut rig, &mut host, &scene, z, frozen, 8);
		let mut resumed = false;
		for _ in 0..6 {
			z += 0.02;
			guest_frame(
				&mut rig,
				&mut host,
				z,
				1.0 / 30.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			resumed |= !close(&body_pose(&rig, &mut host), &held);
		}
		assert!(resumed, "the gait resumed once the ice thaws");
	}

	/// Whether two poses the host drew are the same, to within the f32 the
	/// world computes in: a fiftieth of a millimetre, far under the
	/// smallest swing of a limb.
	#[cfg(not(target_arch = "wasm32"))]
	fn close(one: &[(String, [f32; 3])], other: &[(String, [f32; 3])]) -> bool {
		one.len() == other.len()
			&& one.iter().zip(other).all(|(one, other)| {
				one.0 == other.0
					&& one
						.1
						.iter()
						.zip(&other.1)
						.all(|(one, other)| (one - other).abs() <= 2e-5)
			})
	}

	/// A llama of the room's size, walking the floor at `z` metres ahead
	/// with its eyes on where it is going.
	#[cfg(not(target_arch = "wasm32"))]
	fn llama_walking(z: f64) -> HuskPose {
		HuskPose {
			scale: Vessel::Llama.locomotion().body_height / (2.0 * Vessel::Llama.half_height()),
			ground: Some(-1.45),
			locomotion: Some(reapers_rules::HuskLocomotion {
				state: reapers_rules::HuskMotionState::Walk,
				state_fraction: 0.0,
				support_height: -1.45,
				next_foothold: Some(reapers_rules::Vec3::new(0.9, -1.0, 3.2)),
			}),
			..HuskPose::new(
				Vessel::Llama,
				reapers_rules::Vec3::new(0.0, -1.2, z),
				std::f64::consts::PI,
			)
		}
	}

	/// Freezes the husk where it stands for `frames` guest frames, sampling
	/// the pose the host draws at every display frame, and answers the pose
	/// the ice caught: every sample must be exactly it.
	#[cfg(not(target_arch = "wasm32"))]
	fn held_pose(
		rig: &mut HuskRig,
		host: &mut host::Host,
		scene: &leptoskit::scene3d::client::Scene,
		z: f64,
		frozen: (HuskMood, HuskPlight),
		frames: usize,
	) -> Vec<(String, [f32; 3])> {
		let mut held = None;

		for frame in 0..frames {
			rig.place(&llama_walking(z));
			rig.animate(scene, 1.0 / 30.0, frozen.0, frozen.1);
			host.take(scene);
			host.display();
			host.display();

			for _ in 0..2 {
				let pose = body_pose(rig, host);

				match &held {
					None => held = Some(pose),
					Some(held) => {
						assert!(
							close(held, &pose),
							"frozen frame {frame} moved a limb, a head or a neck"
						);
					}
				}
			}
		}

		held.expect("at least one frame of the freeze")
	}

	#[test]
	fn a_walking_husk_moves_its_legs_and_a_still_one_does_not() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(42));
		let nft = market_listings()
			.into_iter()
			.find(|nft| nft.collection.vessel() == Vessel::Penguin)
			.unwrap();
		let mut rig = HuskRig::spawn(&scene, Vessel::Penguin, &nft);
		scene.take_ops();
		let mut moved_legs = false;
		for frame in 0..30 {
			let mut pose = walker(reapers_rules::HuskMotionState::Walk, 0.0, -1.21, -1.45);
			pose.position.x += 0.015 * f64::from(frame);
			rig.place(&pose);
			rig.animate(
				&scene,
				1.0 / 30.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			moved_legs |= scene.take_ops().iter().any(
				|op| matches!(op, Op::SetPartOffset { part, seconds, .. } if part == "leg_l" && *seconds > 0.0),
			);
		}
		assert!(moved_legs, "the legs keep step");
		let still = walker(reapers_rules::HuskMotionState::Idle, 0.0, -1.21, -1.45);
		for _ in 0..90 {
			rig.place(&still);
			rig.animate(
				&scene,
				1.0 / 30.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
		}
		scene.take_ops();
		rig.place(&still);
		rig.animate(
			&scene,
			1.0 / 30.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		let ops = scene.take_ops();
		assert!(
			ops.iter().all(|op| !matches!(op, Op::SetPartOffset { .. })),
			"a husk standing still sends no part: {ops:?}"
		);
	}

	/// A husk of `vessel` in `scene`, dressed as the first NFT of its kind.
	fn rig_of(scene: &Scene, vessel: Vessel) -> HuskRig {
		let nft = market_listings()
			.into_iter()
			.find(|nft| nft.collection.vessel() == vessel)
			.unwrap();
		HuskRig::spawn(scene, vessel, &nft)
	}

	/// The part offsets among `ops`, by part.
	fn offsets(ops: &[Op]) -> Vec<(String, Transform)> {
		ops.iter()
			.filter_map(|op| {
				match op {
					Op::SetPartOffset { part, offset, .. } => Some((part.clone(), *offset)),
					_ => None,
				}
			})
			.collect()
	}

	/// A plight that has the husk's ward broken and the reap a third of the
	/// way along: afraid, struggling, screaming.
	fn reaped() -> HuskPlight {
		HuskPlight {
			fighting: true,
			ward: 0.0,
			broken: true,
			reap: 0.35,
			..HuskPlight::default()
		}
	}

	/// The signed angle of a turn about `axis`, which it must be about.
	fn angle_about(rotation: [f32; 4], axis: usize) -> f32 {
		let half = rotation[3].clamp(-1.0, 1.0).acos();
		2.0 * half * rotation[axis].signum()
	}

	#[test]
	fn a_reaped_husk_screams_and_its_face_shows_it_within_its_ranges() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(46));
		let mut rig = rig_of(&scene, Vessel::Penguin);
		scene.take_ops();
		let pose = walker(reapers_rules::HuskMotionState::Idle, 0.0, -1.21, -1.45);
		let mut sent = Vec::new();
		for _ in 0..60 {
			rig.place(&pose);
			rig.animate(&scene, 1.0 / 60.0, HuskMood::default(), reaped());
			sent.extend(offsets(&scene.take_ops()));
		}
		let of = |part: &str| {
			sent.iter()
				.filter(|(sent, _)| sent == part)
				.map(|(_, offset)| *offset)
				.collect::<Vec<_>>()
		};
		// The jaw drops, its tip ahead of the hinge going down, and never
		// further than the 43° it is built for.
		let jaw = of("jaw");
		assert!(jaw.iter().any(|jaw| angle_about(jaw.rotation, 0) > 0.4));
		for jaw in &jaw {
			assert!(angle_about(jaw.rotation, 0) <= 0.75 + 1e-4);
			let tip = crate::render::camera::rotate(jaw.rotation, [0.0, 0.0, 0.1]);
			assert!(tip[1] <= 1e-6, "the jaw drops: {tip:?}");
		}
		// The eyes are wide with fear, within 2.4 times their height.
		let eyes = of("eye_l");
		assert!(eyes.iter().any(|eye| eye.scale[1] > 1.3));
		assert!(
			eyes.iter()
				.all(|eye| eye.scale[1] <= 2.4 && eye.scale[0] <= 2.2)
		);
		// The brows lift at their inner ends, within 34° and a twentieth of
		// the half height.
		let lift = Vessel::Penguin.half_height() as f32 / 20.0;
		for (part, inner) in [("brow_l", -0.05), ("brow_r", 0.05)] {
			let brows = of(part);
			let last = brows.last().unwrap();
			let end = crate::render::camera::rotate(last.rotation, [inner, 0.0, 0.0]);
			assert!(end[1] > 0.0, "{part}'s inner end lifts: {end:?}");
			for brow in &brows {
				assert!(angle_about(brow.rotation, 2).abs() <= 0.59 + 1e-4);
				assert!(brow.translation[1].abs() <= lift + 1e-5);
			}
		}
		// It struggles: the tail and the limbs flail, within their ranges.
		let tail = of("tail");
		assert!(
			tail.iter()
				.any(|tail| angle_about(tail.rotation, 1).abs() > 0.05)
		);
		assert!(
			tail.iter()
				.all(|tail| angle_about(tail.rotation, 1).abs() <= 0.47 + 1e-4)
		);
		assert!(rig.expression.flail.abs() > 1e-3);
		assert!(of("leg_l").len() > 10, "the legs kick");
	}

	#[test]
	fn a_player_who_asked_for_less_motion_sees_the_face_but_not_the_thrashing() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(47));
		let mut rig = rig_of(&scene, Vessel::Penguin);
		crate::platform::set_reduced_motion(true);
		scene.take_ops();
		let pose = walker(reapers_rules::HuskMotionState::Idle, 0.0, -1.21, -1.45);
		let mut sent = Vec::new();
		for _ in 0..60 {
			rig.place(&pose);
			rig.animate(&scene, 1.0 / 60.0, HuskMood::default(), reaped());
			sent.extend(offsets(&scene.take_ops()));
			assert_eq!(rig.expression.tail, 0.0);
			assert_eq!(rig.expression.flail, 0.0);
			assert_eq!(rig.expression.head, (0.0, 0.0));
		}
		crate::platform::set_reduced_motion(false);
		assert!(
			sent.iter().all(|(part, _)| part != "tail"),
			"the tail hangs"
		);
		// Its scream and its fear still show, held rather than jerking.
		assert!(sent.iter().any(|(part, _)| part == "jaw"));
		assert!(sent.iter().any(|(part, _)| part == "eye_l"));
		assert!(rig.expression.jaw > 0.5, "{}", rig.expression.jaw);
	}

	#[test]
	fn asking_for_less_motion_mid_hunt_stills_a_husk_already_there() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(50));
		// Spawned with full motion, and thrashing.
		let mut rig = rig_of(&scene, Vessel::Penguin);
		let pose = walker(reapers_rules::HuskMotionState::Idle, 0.0, -1.21, -1.45);
		for _ in 0..30 {
			rig.place(&pose);
			rig.animate(&scene, 1.0 / 60.0, HuskMood::default(), reaped());
		}
		assert!(rig.expression.flail.abs() > 1e-3);
		// The player asks their device for less motion while it struggles:
		// the very next frame holds it.
		crate::platform::set_reduced_motion(true);
		rig.place(&pose);
		rig.animate(&scene, 1.0 / 60.0, HuskMood::default(), reaped());
		let held = rig.expression;
		crate::platform::set_reduced_motion(false);
		assert_eq!(held.flail, 0.0);
		assert_eq!(held.tail, 0.0);
		assert_eq!(held.head, (0.0, 0.0));
	}

	#[test]
	fn a_bird_never_beats_its_wings_quicker_than_a_slow_display_can_draw() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(51));
		let mut rig = rig_of(&scene, Vessel::Bird);
		// Bolting and struggling at once: as hard as it ever beats.
		let mood = HuskMood {
			speed: 10.0 * Vessel::Bird.bolt_speed(),
			..HuskMood::default()
		};
		let mut pose = HuskPose::new(
			Vessel::Bird,
			reapers_rules::Vec3::new(0.0, 0.0, 2.4),
			std::f64::consts::PI,
		);
		let delta = 1.0 / 120.0;
		let mut wound = 0.0;
		for frame in 0..240 {
			pose.position.z += 0.02;
			rig.place(&pose);
			let before = rig.beat;
			rig.animate(&scene, delta, mood, reaped());
			let beaten = (rig.beat - before).rem_euclid(1.0);
			if frame >= 120 {
				wound += beaten;
			}
		}
		assert!(rig.effort > 0.9, "it bolts: {}", rig.effort);
		assert!(rig.reaction.flail().abs() > 1e-3, "it struggles");
		// Over the second second, no more than the ceiling's beats.
		assert!(wound <= WING_MOST_BEATS + 1e-6, "{wound} beats a second");
		assert!(wound > 0.9 * WING_MOST_BEATS, "{wound} beats a second");
	}

	/// The model's nodes that hold a seal, from the seal up to the root.
	fn holding_a_seal(vessel: Vessel) -> Vec<String> {
		let gltf = model::gltf(&husk_model(vessel));
		let nodes = gltf["nodes"].as_array().unwrap();
		let name = |index: usize| nodes[index]["name"].as_str().unwrap_or("").to_owned();
		let parent = |child: usize| {
			nodes.iter().position(|node| {
				node["children"].as_array().is_some_and(|children| {
					children.iter().any(|c| c.as_u64() == Some(child as u64))
				})
			})
		};
		let mut holding = Vec::new();
		for (index, _) in nodes.iter().enumerate() {
			if !name(index).starts_with("seal_") {
				continue;
			}
			let mut at = Some(index);
			while let Some(node) = at {
				holding.push(name(node));
				at = parent(node);
			}
		}
		holding
	}

	/// A husk of `vessel` fought under `plight` for two and a half seconds,
	/// drawn twice: once for a player with full motion and once for one who
	/// asked for less. It turns, is struck, and then leaps off the room's
	/// grid (rising and falling a third of a metre over a third of a second)
	/// and lands. Hands `frame` both rigs and the ops of that frame.
	fn fought_and_leaping(
		vessel: Vessel,
		plight: HuskPlight,
		mut frame: impl FnMut(u32, &HuskRig, &HuskRig, &[Op]),
	) {
		let scene = Scene::new(leptoskit::scene3d::SceneId(48));
		let mut lively = rig_of(&scene, vessel);
		let mut still = rig_of(&scene, vessel);
		scene.take_ops();
		for at in 0..150 {
			let mut pose = HuskPose::new(
				vessel,
				reapers_rules::Vec3::new(0.3, -0.6, 2.4),
				std::f64::consts::PI + 0.02 * f64::from(at.min(90)),
			);
			pose.position.x += 0.01 * f64::from(at.min(90));
			if (100..120).contains(&at) {
				let flight = f64::from(at - 100) / 20.0;
				pose.leaping = true;
				pose.position.y += 4.0 * 0.33 * flight * (1.0 - flight);
				pose.position.z += 0.4 * flight;
			} else if at >= 120 {
				pose.position.z += 0.4;
			}
			for (rig, reduced) in [(&mut lively, false), (&mut still, true)] {
				crate::platform::set_reduced_motion(reduced);
				if at == 20 {
					rig.hit(Some(2), 1.0, true);
				}
				rig.place(&pose);
				rig.animate(&scene, 1.0 / 60.0, HuskMood::default(), plight);
			}
			crate::platform::set_reduced_motion(false);
			frame(at, &lively, &still, &scene.take_ops());
		}
	}

	#[test]
	fn seals_stay_where_the_rules_put_them_while_the_ward_holds() {
		for vessel in [
			Vessel::Ape,
			Vessel::Bird,
			Vessel::Llama,
			Vessel::Penguin,
			Vessel::Robot,
		] {
			let holding = holding_a_seal(vessel);
			assert!(holding.iter().any(|name| name.starts_with("seal_")));
			// Fought, struck, turning and leaping while its ward holds.
			let plight = HuskPlight {
				fighting: true,
				ward: 0.6,
				fury: 0.4,
				..HuskPlight::default()
			};
			fought_and_leaping(vessel, plight, |_, lively, still, ops| {
				// The body, and so every seal on it, is placed and carried
				// alike, through the leap and its landing too: the lively
				// parts move nothing that holds a seal.
				assert_eq!(lively.sent.unwrap().0, still.sent.unwrap().0, "{vessel:?}");
				assert_eq!(lively.sent.unwrap().1, still.sent.unwrap().1, "{vessel:?}");
				for (part, _) in offsets(ops) {
					assert!(
						!holding.contains(&part),
						"{vessel:?} moved {part}, which holds a seal"
					);
				}
			});
		}
	}

	#[test]
	fn once_the_ward_breaks_a_leap_off_the_grid_stretches_and_squashes() {
		// The same fight and leap with its ward broken: nothing is left to
		// strike, so the body springs about its feet as it takes off and
		// lands, for a player with full motion only.
		let plight = HuskPlight {
			fighting: true,
			ward: 0.0,
			broken: true,
			..HuskPlight::default()
		};
		let mut bounced = false;
		fought_and_leaping(Vessel::Penguin, plight, |at, lively, still, _| {
			let (lively, still) = (lively.sent.unwrap(), still.sent.unwrap());
			assert_eq!(lively.0, still.0, "the root the rules place never moves");
			if at >= 100 && (lively.1.scale[1] - still.1.scale[1]).abs() > 1e-3 {
				bounced = true;
			}
		});
		assert!(bounced, "the leap's take-off or landing springs the body");
	}

	/// A llama turning on the spot for half a second and then still, the
	/// rules turning it sixty times a second and the display drawing it
	/// `rate` times: its tail's swing every tenth of a second.
	fn tail_turning(rate: u32) -> Vec<f64> {
		let scene = Scene::new(leptoskit::scene3d::SceneId(49));
		let mut rig = rig_of(&scene, Vessel::Llama);
		let mut swung = Vec::new();
		let at = |tick: f64| {
			let mut pose = llama_walking(2.2);
			pose.heading = std::f64::consts::PI + 1.2 * tick.min(30.0) / 60.0;
			pose
		};
		rig.place(&at(0.0));
		rig.animate(&scene, 0.0, HuskMood::default(), HuskPlight::default());
		for frame in 1..=2 * rate {
			let tick = (f64::from(frame) / f64::from(rate) * 60.0 + 1e-9).floor();
			rig.place(&at(tick));
			rig.animate(
				&scene,
				1.0 / f64::from(rate),
				HuskMood::default(),
				HuskPlight::default(),
			);
			if frame % (rate / 10) == 0 {
				swung.push(rig.expression.tail);
			}
		}
		swung
	}

	#[test]
	fn a_tail_swings_out_behind_a_turn_and_settles_the_same_at_any_frame_rate() {
		let sixty = tail_turning(60);
		// The heading grows, so the body's yaw shrinks: the tail is left
		// behind it, on the other side, and comes back once it stops.
		let most = sixty.iter().copied().fold(0.0_f64, f64::max);
		assert!(most > 0.1 && most <= TAIL_MOST, "{sixty:?}");
		assert!(sixty.last().unwrap().abs() < 2e-3, "{sixty:?}");
		for rate in [30, 120] {
			let other = tail_turning(rate);
			assert_eq!(other.len(), sixty.len());
			for (one, two) in sixty.iter().zip(&other) {
				assert!(
					(one - two).abs() < 0.02,
					"{rate} Hz: {sixty:?} against {other:?}"
				);
			}
		}
	}

	/// A llama walking for two seconds, the rules moving it sixty times a
	/// second and the display drawing it `rate` times: where its root and
	/// lift are, and how its legs and gaze are carried, every tenth of a
	/// second once its stride has faded in from when it was first seen.
	fn walked_at(rate: u32) -> Vec<(Transform, Transform, Carriage)> {
		let scene = Scene::new(leptoskit::scene3d::SceneId(45));
		let nft = market_listings()
			.into_iter()
			.find(|nft| nft.collection.vessel() == Vessel::Llama)
			.unwrap();
		let mut rig = HuskRig::spawn(&scene, Vessel::Llama, &nft);
		let mut shown = Vec::new();
		let walking = HuskMood {
			speed: 0.6,
			..HuskMood::default()
		};
		// Seen first where it starts, at the rules' first tick.
		rig.place(&llama_walking(2.2));
		rig.animate(&scene, 0.0, walking, HuskPlight::default());
		for frame in 1..=2 * rate {
			let seconds = f64::from(frame) / f64::from(rate);
			// The rules' latest tick by now, as the controller plays them.
			let tick = (seconds * 60.0 + 1e-9).floor();
			rig.place(&llama_walking(2.2 + 0.6 * tick / 60.0));
			rig.animate(
				&scene,
				1.0 / f64::from(rate),
				walking,
				HuskPlight::default(),
			);
			scene.take_ops();
			if frame > rate && frame % (rate / 10) == 0 {
				let (root, lift, _) = rig.sent.unwrap();
				shown.push((root, lift, rig.carriage));
			}
		}
		shown
	}

	/// A husk the rules move sixty times a second, drawn at 120 Hz: every
	/// rules tick is shown halfway as well as at its end, rising and falling
	/// through a leap, and the leap lands where a 60 Hz display lands it.
	#[test]
	fn a_husk_at_120_hz_is_drawn_between_the_ticks_of_a_60_hz_leap() {
		use reapers_rules::HuskMotionState;

		const TICKS: u32 = 24;
		const SUPPORT: f64 = -1.45;
		const HEIGHT: f64 = 0.9;
		// A parabola: up over the first half of the leap, down over the
		// second, and back on the surface it left at both ends.
		let leap = |tick: u32| {
			let progress = f64::from(tick) / f64::from(TICKS);
			let height = HEIGHT * 4.0 * progress * (1.0 - progress);
			walker(HuskMotionState::Air, progress, SUPPORT + height, SUPPORT)
		};
		let scene = Scene::new(leptoskit::scene3d::SceneId(66));
		let mut rig = rig_of(&scene, Vessel::Penguin);
		rig.place(&leap(0));
		rig.animate(&scene, 0.0, HuskMood::default(), HuskPlight::default());
		scene.take_ops();
		let sent_root = |scene: &Scene, rig: &HuskRig| {
			scene
				.take_ops()
				.into_iter()
				.find_map(|op| {
					match op {
						Op::SetTransform { node, transform } if node == rig.root => {
							Some(transform.translation)
						}
						_ => None,
					}
				})
				.expect("the root is sent every frame the husk moves")
		};
		let (mut rose, mut fell) = (false, false);
		for tick in 1..=TICKS {
			// The rules put it here once this tick; the display draws twice.
			rig.place(&leap(tick));
			let before = rig.drawn_place().0;
			rig.animate(
				&scene,
				1.0 / 120.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			let halfway = rig.drawn_place().0;
			assert_eq!(
				sent_root(&scene, &rig),
				halfway,
				"the halfway frame is sent"
			);
			rig.animate(
				&scene,
				1.0 / 120.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			let endpoint = rig.drawn_place().0;
			assert_eq!(sent_root(&scene, &rig), endpoint, "the tick's end is sent");
			let movement = endpoint[1] - before[1];
			assert!(movement.abs() > 1e-3, "tick {tick} did not move the husk");
			rose |= movement > 0.0;
			fell |= movement < 0.0;
			let (low, high) = (before[1].min(endpoint[1]), before[1].max(endpoint[1]));
			assert!(
				(halfway[1] - before[1].midpoint(endpoint[1])).abs() < 1e-6,
				"tick {tick}: {} is not halfway between {} and {}",
				halfway[1],
				before[1],
				endpoint[1]
			);
			assert!(
				halfway[1] > low && halfway[1] < high,
				"tick {tick}: {} is not between {} and {}",
				halfway[1],
				before[1],
				endpoint[1]
			);
		}
		assert!(rose, "the leap rises");
		assert!(fell, "the leap falls");
		// The same leap drawn once a rules tick lands in the same place.
		let mut sixty = rig_of(&scene, Vessel::Penguin);
		sixty.place(&leap(0));
		sixty.animate(&scene, 0.0, HuskMood::default(), HuskPlight::default());
		for tick in 1..=TICKS {
			sixty.place(&leap(tick));
			sixty.animate(
				&scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
		}
		let landed = |rig: &HuskRig| rig.sent.expect("the husk was placed").0.translation;
		assert_eq!(
			landed(&rig),
			landed(&sixty),
			"120 Hz lands where 60 Hz does"
		);
		assert!(
			(landed(&rig)[1] - SUPPORT as f32).abs() < 1e-6,
			"the leap ends on its support: {}",
			landed(&rig)[1]
		);
	}

	#[cfg(not(target_arch = "wasm32"))]
	#[test]
	fn a_husk_moves_the_same_at_any_frame_rate() {
		let sixty = walked_at(60);
		let near =
			|a: &[f32], b: &[f32], by: f32| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by);
		for rate in [30, 120] {
			let other = walked_at(rate);
			assert_eq!(other.len(), sixty.len());
			for (at, (one, two)) in sixty.iter().zip(&other).enumerate() {
				// The root is carried toward the rules' place over one of their
				// ticks: at most that tick's walk behind it.
				assert!(
					near(&one.0.translation, &two.0.translation, 0.6 / 60.0),
					"{rate} Hz root at {at}: {:?} {:?}",
					one.0.translation,
					two.0.translation
				);
				assert!(
					near(&one.1.translation, &two.1.translation, 1e-3),
					"{rate} Hz lift at {at}: {:?} {:?} {:?} {:?}",
					one.1.translation,
					two.1.translation,
					one.2,
					two.2
				);
				assert!(near(&one.1.rotation, &two.1.rotation, 1e-3));
				for (a, b) in one.2.limbs.iter().zip(two.2.limbs) {
					assert!(
						(a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3,
						"{rate} Hz limbs at {at}: {:?} {:?}",
						one.2.limbs,
						two.2.limbs
					);
				}
				assert!((one.2.look.0 - two.2.look.0).abs() < 1e-3);
				assert!((one.2.look.1 - two.2.look.1).abs() < 1e-3);
				for (name, one, two) in [
					("head nod", one.2.head_nod, two.2.head_nod),
					("neck lag", one.2.neck_lag, two.2.neck_lag),
					("ears", one.2.ears, two.2.ears),
				] {
					assert!(
						(one - two).abs() < 1e-2,
						"{rate} Hz {name} at {at}: {one} {two}"
					);
				}
			}
		}
	}

	#[test]
	fn reduced_motion_keeps_the_bird_level_through_its_wingbeat() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(61));
		let mut rig = rig_of(&scene, Vessel::Bird);
		rig.lively = false;
		rig.beat = 0.25;
		let downstroke = rig.carry(&rig.carriage, HuskPlight::default());
		rig.beat = 0.75;
		let upstroke = rig.carry(&rig.carriage, HuskPlight::default());
		assert_eq!(downstroke.translation, upstroke.translation);
		assert_eq!(downstroke.rotation, upstroke.rotation);
	}

	#[test]
	fn a_bird_is_carried_by_its_wing_stroke() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(61));
		let mut rig = rig_of(&scene, Vessel::Bird);
		let mood = HuskMood {
			speed: Vessel::Bird.bolt_speed(),
			..HuskMood::default()
		};
		let mut pose = HuskPose::new(Vessel::Bird, reapers_rules::Vec3::new(0.0, 0.2, 2.4), 0.0);
		let mut samples = Vec::new();
		for frame in 0..240 {
			pose.position.z += 0.02;
			rig.place(&pose);
			rig.animate(&scene, 1.0 / 60.0, mood, HuskPlight::default());
			scene.take_ops();
			if frame > 60 {
				let lift = f64::from(rig.sent.expect("the bird was placed").1.translation[1]);
				samples.push((rig.beat, lift));
			}
		}
		let lowest = samples
			.iter()
			.map(|(_, lift)| *lift)
			.fold(f64::INFINITY, f64::min);
		let highest = samples
			.iter()
			.map(|(_, lift)| *lift)
			.fold(f64::NEG_INFINITY, f64::max);
		assert!(
			highest - lowest > 0.01,
			"the wing stroke does not carry the body: {lowest} to {highest}"
		);
		// The body is highest at the bottom of the downstroke, not on a
		// clock of its own.
		let mean = |near: f64| {
			let lifts: Vec<f64> = samples
				.iter()
				.filter(|(beat, _)| wrap_angle(beat - near).abs() < 0.2)
				.map(|(_, lift)| *lift)
				.collect();
			lifts.iter().sum::<f64>() / lifts.len() as f64
		};
		assert!(
			mean(0.25) > mean(0.75) + 0.01,
			"the body does not rise on the downstroke: {} against {}",
			mean(0.25),
			mean(0.75)
		);
	}

	#[test]
	fn a_bird_tucks_its_wings_in_a_leap_and_reaches_for_the_landing() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(62));
		let mut rig = rig_of(&scene, Vessel::Bird);
		let held = |state, fraction, leaping| {
			HuskPose {
				leaping,
				locomotion: Some(reapers_rules::HuskLocomotion {
					state,
					state_fraction: fraction,
					support_height: -1.45,
					next_foothold: None,
				}),
				..HuskPose::new(Vessel::Bird, reapers_rules::Vec3::new(0.0, 0.2, 2.4), 0.0)
			}
		};
		// Flying level: the wings fold a little on every upstroke and reach
		// level again on the downstroke.
		let mut folds = Vec::new();
		let level = held(reapers_rules::HuskMotionState::Idle, 0.0, false);
		for _ in 0..120 {
			rig.place(&level);
			rig.animate(
				&scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			scene.take_ops();
			folds.push(rig.expression.wing_fold);
		}
		assert!(
			folds.iter().copied().fold(0.0_f64, f64::max) > 0.05,
			"the wings never fold on an upstroke: {folds:?}"
		);
		assert!(
			folds.iter().copied().fold(f64::INFINITY, f64::min) < 1e-9,
			"the wings never reach on a downstroke: {folds:?}"
		);
		// Tucked at the top of a leap, reaching for its landing.
		let mut tucked = 0.0_f64;
		for _ in 0..12 {
			rig.place(&held(reapers_rules::HuskMotionState::Air, 0.3, true));
			rig.animate(
				&scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			scene.take_ops();
			tucked = tucked.max(rig.expression.wing_fold);
		}
		let mut reaching = f64::INFINITY;
		for _ in 0..12 {
			rig.place(&held(reapers_rules::HuskMotionState::Air, 0.95, true));
			rig.animate(
				&scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			scene.take_ops();
			reaching = reaching.min(rig.expression.wing_fold);
		}
		assert!(tucked > 0.25, "the leap does not tuck the wings: {tucked}");
		assert!(
			tucked > reaching + 0.1,
			"the landing does not reach with the wings: {tucked} against {reaching}"
		);
	}

	#[test]
	fn every_pivot_a_creature_moves_is_in_its_model() {
		for vessel in [
			Vessel::Ape,
			Vessel::Bird,
			Vessel::Llama,
			Vessel::Penguin,
			Vessel::Robot,
		] {
			let build = crate::render::gait::build(vessel).unwrap();
			let names = model::node_names(&husk_model(vessel));
			let features = features(vessel).unwrap();
			let eyes: &[&str] = if features.band {
				&["eyes"]
			} else {
				&["eye_l", "eye_r"]
			};
			let pivots = build
				.limbs
				.iter()
				.map(|limb| limb.part)
				.chain([build.head, "jaw", "brow_l", "brow_r"])
				.chain(eyes.iter().copied())
				.chain(features.tail.then_some("tail"))
				.chain(
					if features.wings {
						["wing_l", "wing_r"].as_slice()
					} else {
						&[]
					}
					.iter()
					.copied(),
				)
				.chain(
					if features.ears {
						["ear_l", "ear_r"].as_slice()
					} else {
						&[]
					}
					.iter()
					.copied(),
				)
				.chain(build.neck);
			for pivot in pivots {
				assert!(
					names.iter().any(|name| name == pivot),
					"{vessel:?} has no {pivot}"
				);
			}
		}
	}
}
