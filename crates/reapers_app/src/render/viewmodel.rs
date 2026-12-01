//! What the reaper sees of itself: a skeletal right arm holding the chosen
//! weapon low in the bottom right of the view, and a left arm that comes up
//! to reload and to throw the orb. The Flutter `ViewmodelRig`, on
//! `leptoskit_3d`.
//!
//! It is one model, `viewmodel.glb`, in a scene of its own with a fixed
//! camera at the eye, drawn over the hunt. Nothing in it is animated by a
//! clip: every tick the rig turns [`super::arms::pose`] into part offsets,
//! which the host eases over the tick on its own display clock, so the
//! arms move at the display's rate while the game samples at thirty ticks
//! a second.
//!
//! Each moving part is one mesh with one material: at most six draws for
//! the busiest moment, a reload or a throw. `viewmodel_budget`'s tests hold
//! every action to that, and to six thousand triangles, by reading the
//! built model.
//!
//! The pistol's six chambers and the knife's three notches show the rules'
//! counts on the weapons themselves (art bible §6.5): a spent round or dive
//! sinks its light, and a reload or a returning charge lights it again. The
//! count is the rules' own; there is no second number on the HUD.

use leptoskit::scene3d::Backdrop;
use leptoskit::scene3d::MaterialOverride;
use leptoskit::scene3d::Op;
use leptoskit::scene3d::PrintTarget;
use leptoskit::scene3d::Transform;
use leptoskit::scene3d::client::Scene;
use reapers_rules::Archetype;
use reapers_rules::BladeRules;
use reapers_rules::GunRules;

use super::arms::ArmPose;
use super::arms::DrumPose;
use super::arms::LeftHolds;
use super::arms::Pose;
use super::camera::Point;
use super::juice::Shake;
use super::print::Framing;
use super::print::Inking;
use super::puppet::Puppet;
use super::turn::add;
use super::turn::axis_angle;
use super::turn::inverse;
use super::turn::lerp;
use super::turn::multiply;
use super::turn::nlerp;
use super::turn::rotate;
use super::turn::scale;
use super::turn::sub;
use super::turn::view_turn;
use crate::ink::ReaperInk;
use crate::theme::Rgb;

/// The model.
pub const VIEWMODEL_MODEL: &str = "models/viewmodel.glb";

/// The view's own camera: about 55 degrees tall, at the eye.
pub const VIEWMODEL_FOV: f32 = 55.0 * std::f32::consts::PI / 180.0;

/// Soul light, in linear RGB: the colour of every glow the reaper makes.
pub const SOUL: [f32; 3] = [0.36, 1.0, 0.8];

/// Where the grip rests, low in the bottom right of a portrait view (x
/// right, y up, z away from the eye).
const REST: Point = [0.078, -0.2, 0.47];
/// The arm turned in toward the middle and raised, so the forearm runs
/// away to the bottom right corner, and canted inward.
const REST_TURN: [f32; 3] = [-0.3, 0.24, -0.12];
/// The hand bent at the wrist to bring the weapon back level.
const REST_WRIST: [f32; 3] = [0.08, -0.2, -0.06];

// Where the parts' pivots sit in the model, glTF's frame (+Z toward the
// muzzle, +Y up), from art/blender/viewmodel_parts. A test reads them back
// out of the model.
/// The elbow, from the grip.
pub const ELBOW: Point = [0.012, -0.035, -0.44];
/// The wrist, from the grip.
pub const WRIST: Point = [0.0, 0.0, -0.139_96];
/// The pistol's trigger, from the grip: what an active reload spins about.
pub const TRIGGER: Point = [0.0, 0.028, 0.02];
/// The pistol's drum, from its grip.
pub const DRUM: Point = [0.0, 0.058, 0.027];
/// The pistol's muzzle, from its grip.
pub const MUZZLE: Point = [0.0, 0.0752, 0.236];
/// The left palm, from the left arm's grip.
pub const PALM: Point = [-0.004, 0.0, 0.004];
/// The scythe's blade, from its grip, at full size.
const SCYTHE_HEAD: Point = [0.5, 1.45, 0.0];
/// The crane's hinge, along the frame's left under the drum, from the
/// pistol's grip; and how far the crane swings out about it, in radians.
/// The crane's own swing is a morph of the pistol
/// (`art/blender/viewmodel_parts/grave_pistol.py`).
pub const HINGE: Point = [0.014, 0.028, 0.051];
const CRANE_OPEN: f32 = 1.57;
/// How fast the spent drum is thrown off the crane, in the view, in metres a
/// second: down, a little left, and toward the eye. And how fast it tumbles.
const THROWN: Point = [-0.3, -0.75, 0.25];
const TUMBLE: [f32; 2] = [17.0, 7.0];
const GRAVITY: f32 = 9.81;
/// The knife's point, from its grip.
pub const KNIFE_TIP: Point = [0.003, 0.268, 0.0];

/// How a weapon sits in the fist: leaned forward so a long weapon's head
/// comes into view, turned about its haft, shrunk to read at arm's length,
/// and the arm moved and turned to suit it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
	lean: f32,
	twist: f32,
	scale: f32,
	rest: Point,
	turn: [f32; 3],
	wrist: [f32; 3],
}

/// The grave pistol, the bone knife and the scythe in the model.
const PISTOL: &str = "weapon_gravePistol";
const KNIFE: &str = "weapon_boneKnife";
const SCYTHE: &str = "weapon_scythe";

/// The parts that carry a count: the pistol's drum, whose six chambers face
/// the eye, and the knife's one blade, its three notches cut in the spine.
/// The lights are meshes of their own so print can show them in the spot.
pub(crate) const CHAMBERS: &str = "pistol_drum_chambers";
pub(crate) const NOTCHES: &str = "knife_notches";

/// The morph target of each chamber and notch, in the model's own order: a
/// spent one sinks its light into the drum or the blade and leaves the void.
const CHAMBER_TARGETS: [&str; 6] = [
	"spent_0", "spent_1", "spent_2", "spent_3", "spent_4", "spent_5",
];
const NOTCH_TARGETS: [&str; 3] = ["spent_0", "spent_1", "spent_2"];

/// What the weapons in hand hold: rounds loaded in the pistol's drum, and
/// dives the knife has ready. Both are the rules' own counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
	pub rounds: i64,
	pub dives: i64,
}

impl Counts {
	/// Every chamber loaded and every notch lit.
	pub const FULL: Self = Self {
		rounds: GunRules::ROUNDS,
		dives: BladeRules::DIVE_CHARGES,
	};

	/// The chambers spent, from the first shot's chamber 0 round the drum,
	/// between none and all six.
	fn spent_rounds(self) -> usize {
		(GunRules::ROUNDS - self.rounds).clamp(0, GunRules::ROUNDS) as usize
	}

	/// The notches spent: notch 0, nearest the guard, first, between none
	/// and all three.
	fn spent_dives(self) -> usize {
		(BladeRules::DIVE_CHARGES - self.dives).clamp(0, BladeRules::DIVE_CHARGES) as usize
	}

	/// The weight each chamber takes: 1 when spent, 0 while loaded.
	fn chambers(self) -> [f32; 6] {
		weights(self.spent_rounds())
	}

	/// The weight each notch takes: 1 when spent, 0 while lit.
	fn notches(self) -> [f32; 3] {
		weights(self.spent_dives())
	}
}

/// `N` weights of which the first `spent` are 1, the rest 0.
fn weights<const N: usize>(spent: usize) -> [f32; N] {
	std::array::from_fn(|index| if index < spent { 1.0 } else { 0.0 })
}

/// The part the right hand holds for a slot of `archetype`, if any. Every
/// class weapon is drawn as the scythe until its own is built. The art is
/// thrown, not held, so its hand is empty.
pub const fn weapon_part(archetype: Archetype) -> Option<&'static str> {
	match archetype {
		Archetype::Gun => Some(PISTOL),
		Archetype::Blade => Some(KNIFE),
		Archetype::Heavy => Some(SCYTHE),
		Archetype::Art => None,
	}
}

const fn hold(archetype: Archetype) -> Hold {
	match archetype {
		// The pistol is held further out than the arm's rest, a little up and
		// right, its muzzle tipped down: the hand on its grip sits near where
		// the bible's proof has it, about (300, 640) on a phone, clear of
		// FIRE; the barrel is still seen from its side, so it reads as a
		// barrel; and the whole of it, flared mouth and all, stays right of
		// the column under the sight at the height of a kick (§6.5).
		Archetype::Gun => {
			Hold {
				lean: 0.0,
				twist: 0.0,
				scale: 1.0,
				rest: [0.02, 0.04, 0.22],
				turn: [0.0, -0.25, 0.0],
				wrist: [0.0; 3],
			}
		}
		// The art is thrown from an empty hand, held as the pistol once was.
		Archetype::Art => {
			Hold {
				lean: 0.0,
				twist: 0.0,
				scale: 1.0,
				rest: [0.0, 0.04, 0.06],
				turn: [0.0, -0.1, 0.0],
				wrist: [0.0; 3],
			}
		}
		Archetype::Blade => {
			Hold {
				lean: 0.5,
				twist: 0.0,
				scale: 1.0,
				rest: [0.01, 0.07, 0.24],
				turn: [0.0; 3],
				wrist: [0.0, -0.35, 0.0],
			}
		}
		Archetype::Heavy => {
			Hold {
				lean: 0.95,
				twist: -0.4,
				scale: 0.42,
				rest: [0.015, 0.05, 0.2],
				turn: [0.0, -0.1, 0.0],
				wrist: [0.0; 3],
			}
		}
	}
}

/// A place and a turn (and a size), and what is under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
	pub at: Point,
	pub turn: [f32; 4],
	pub size: f32,
}

impl Frame {
	pub const IDENTITY: Self = Self {
		at: [0.0; 3],
		turn: [0.0, 0.0, 0.0, 1.0],
		size: 1.0,
	};

	pub const fn turned(turn: [f32; 4]) -> Self {
		Self {
			at: [0.0; 3],
			turn,
			size: 1.0,
		}
	}

	pub const fn at(at: Point) -> Self {
		Self {
			at,
			turn: [0.0, 0.0, 0.0, 1.0],
			size: 1.0,
		}
	}

	/// `local`, as seen from outside this frame.
	#[must_use]
	pub fn then(self, local: Self) -> Self {
		Self {
			at: self.point(local.at),
			turn: multiply(self.turn, local.turn),
			size: self.size * local.size,
		}
	}

	pub fn point(self, local: Point) -> Point {
		add(self.at, rotate(self.turn, scale(local, self.size)))
	}

	pub const fn transform(self) -> Transform {
		Transform {
			translation: self.at,
			rotation: self.turn,
			scale: [self.size; 3],
		}
	}
}

/// From the arms' frame (z away from the eye) to the view's (the eye looks
/// down -Z).
const fn view(point: Point) -> Point {
	[point[0], point[1], -point[2]]
}

/// The arm model faces the other way from the eye: its muzzle runs toward
/// +Z.
const FLIP: [f32; 4] = [0.0, 1.0, 0.0, 0.0];

/// Where everything is, in the view, for one pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
	/// `vm_right` and `vm_wrist_r`'s offsets.
	pub arm: Frame,
	pub wrist: [f32; 4],
	/// The held weapon's own frame, in the view: where any point of its
	/// model is.
	pub weapon: Frame,
	/// The weapon's grip, the pistol's muzzle and a heavy weapon's head,
	/// in the view.
	pub grip: Point,
	pub muzzle: Point,
	pub head: Point,
	/// Where the elbow is: what a swing turns about.
	pub elbow: Point,
	/// `pistol_cylinder`'s offset: the drum on its crane, or falling.
	pub drum: Frame,
	/// `vm_left`'s offset, while it shows.
	pub left: Option<Frame>,
}

/// Where the arms are for `pose`, with the weapon of a slot of `archetype`
/// in hand.
pub fn place(archetype: Archetype, pose: &Pose) -> Placed {
	let hold = hold(archetype);
	let arm_pose: &ArmPose = &pose.arm;
	let rest_turn = multiply(
		view_turn(
			REST_TURN[0] + hold.turn[0],
			REST_TURN[1] + hold.turn[1],
			REST_TURN[2] + hold.turn[2],
		),
		FLIP,
	);
	let elbow = rotate(rest_turn, ELBOW);
	let turn = view_turn(arm_pose.yaw, arm_pose.pitch, arm_pose.roll);
	let pivot = add(
		view(add(
			add(REST, hold.rest),
			[arm_pose.x, arm_pose.y, arm_pose.z],
		)),
		elbow,
	);
	let arm = Frame {
		at: sub(pivot, rotate(turn, elbow)),
		turn: multiply(turn, rest_turn),
		size: 1.0,
	};
	// The wrist turns in the view's sense, about the wrist.
	let wrist_view = view_turn(
		REST_WRIST[0] + hold.wrist[0] + arm_pose.wrist_yaw,
		REST_WRIST[1] + hold.wrist[1] + arm_pose.wrist_pitch,
		REST_WRIST[2] + hold.wrist[2] + arm_pose.wrist_roll,
	);
	let hand_turn = multiply(wrist_view, arm.turn);
	// The forearm swung about the wrist, which stays where it is.
	let swung = multiply(
		view_turn(arm_pose.elbow_yaw, arm_pose.elbow_pitch, 0.0),
		arm.turn,
	);
	let arm = Frame {
		at: sub(arm.point(WRIST), rotate(swung, WRIST)),
		turn: swung,
		size: 1.0,
	};
	let wrist = multiply(inverse(arm.turn), hand_turn);
	let hand = arm.then(Frame::at(WRIST)).then(Frame::turned(wrist));
	let socket = hand.then(Frame::at(scale(WRIST, -1.0)));
	let spun = socket
		.then(Frame::at(TRIGGER))
		.then(Frame::turned(axis_angle([1.0, 0.0, 0.0], arm_pose.spin)));
	let weapon_frame = spun.then(Frame::at(scale(TRIGGER, -1.0))).then(held(hold));
	let left = pose.left.map(|left| {
		let free = Frame {
			at: view(left.at),
			turn: multiply(view_turn(left.yaw, left.pitch, left.roll), FLIP),
			size: 1.0,
		};
		if left.to_drum <= 0.0 || archetype != Archetype::Gun {
			return free;
		}
		let turn = nlerp(
			free.turn,
			multiply(
				weapon_frame.turn,
				multiply(
					axis_angle([0.0, 0.0, 1.0], left.drum_turn),
					axis_angle([1.0, 0.0, 0.0], HAND_TO_DRUM),
				),
			),
			left.to_drum,
		);
		// The palm, and the drum in it, in line with the crane's pin.
		let palm = weapon_frame.point(on_crane(&pose.drum).at);
		let docked = sub(palm, rotate(turn, PALM));
		Frame {
			at: lerp(free.at, docked, left.to_drum),
			turn,
			size: 1.0,
		}
	});
	Placed {
		arm,
		wrist,
		weapon: weapon_frame,
		grip: socket.at,
		muzzle: weapon_frame.point(MUZZLE),
		head: weapon_frame.point(SCYTHE_HEAD),
		elbow: arm.point(ELBOW),
		drum: drum(&pose.drum, weapon_frame),
		left,
	}
}

/// How the left hand is turned to what its palm holds round a drum: the
/// drum's axis runs through the fist, its chambers at the thumb, and the
/// forearm hangs square to it.
const HAND_TO_DRUM: f32 = -std::f32::consts::FRAC_PI_2;

/// Where a drum on the crane is, in the pistol's frame, swung out and stood
/// back along the pin as `drum` says.
fn on_crane(drum: &DrumPose) -> Frame {
	let swung = axis_angle([0.0, 0.0, 1.0], -CRANE_OPEN * drum.crane);
	let from_hinge = add(sub(DRUM, HINGE), [0.0, 0.0, -drum.back]);
	Frame {
		at: add(HINGE, rotate(swung, from_hinge)),
		turn: multiply(swung, axis_angle([0.0, 0.0, 1.0], drum.spin)),
		size: 1.0,
	}
}

/// The drum's offset from where it rests in the pistol, whose frame is
/// `weapon`: on its crane, or thrown off it and falling, as anything falls
/// in the view.
fn drum(drum: &DrumPose, weapon: Frame) -> Frame {
	let mut frame = on_crane(drum);
	if drum.fallen > 0.0 {
		let t = drum.fallen;
		let fall = add(scale(THROWN, t), [0.0, -0.5 * GRAVITY * t * t, 0.0]);
		frame.at = add(frame.at, rotate(inverse(weapon.turn), fall));
		frame.turn = multiply(
			axis_angle([1.0, 0.0, 0.0], TUMBLE[0] * t),
			multiply(axis_angle([0.0, 1.0, 0.0], TUMBLE[1] * t), frame.turn),
		);
	}
	frame.at = sub(frame.at, DRUM);
	frame
}

/// How the weapon sits in its socket.
fn held(hold: Hold) -> Frame {
	Frame {
		at: [0.0; 3],
		turn: multiply(
			axis_angle([1.0, 0.0, 0.0], hold.lean),
			axis_angle([0.0, 1.0, 0.0], hold.twist),
		),
		size: hold.scale,
	}
}

/// Every part the rig shows or hides, and whether it shows for `pose`, with
/// the weapon of a slot of `archetype` in hand. A hidden part hides
/// everything under it.
pub fn visibility(archetype: Archetype, pose: &Pose) -> [(&'static str, bool); 10] {
	let holds = pose.left.map_or(LeftHolds::Nothing, |left| left.holds);
	let held = weapon_part(archetype);
	[
		(PISTOL, held == Some(PISTOL)),
		(KNIFE, held == Some(KNIFE)),
		(SCYTHE, held == Some(SCYTHE)),
		("pistol_drum", !pose.drum.gone),
		// The count is hidden while the left hand holds the orb, the draw the
		// count would otherwise be a seventh of.
		(
			CHAMBERS,
			held == Some(PISTOL) && !pose.drum.gone && holds == LeftHolds::Nothing,
		),
		(NOTCHES, held == Some(KNIFE)),
		("vm_left", pose.left.is_some()),
		("viewmodel_soul_cylinder", holds == LeftHolds::Drum),
		("viewmodel_orb_held", holds == LeftHolds::Orb),
		("vm_trail", pose.trail > 0.01),
	]
}

/// The first-person arms in a scene of their own.
pub struct ViewmodelRig {
	puppet: Puppet,
	/// The light the arms print in: the reaper's own.
	spot: Rgb,
}

impl ViewmodelRig {
	/// Brings the arms into `scene`, with its camera at the eye and the
	/// light they are seen in, over a transparent ground, printed in `spot`,
	/// the reaper's light.
	pub fn spawn(scene: &Scene, spot: Rgb) -> Self {
		scene.push(Op::SetCamera {
			transform: Transform::IDENTITY,
			fov_y: VIEWMODEL_FOV,
			near: 0.02,
			far: 20.0,
		});
		Framing::FirstPerson.apply(scene);
		scene.push(Op::SetBackdrop(Backdrop::Transparent));
		let mut puppet = Puppet::spawn(scene, VIEWMODEL_MODEL, None);
		puppet.material(scene, "vm_trail", glow(1.0));
		let rig = Self { puppet, spot };
		rig.print(scene);
		rig
	}

	/// Prints the arms in the reaper's light, over the camera (art bible
	/// §6.5). A heavy swing's trail is a smear: filled key, with no line
	/// (§11.4).
	fn print(&self, scene: &Scene) {
		let inking = Inking::Reaper(ReaperInk::arm(self.spot));
		super::print::print(scene, self.puppet.node, VIEWMODEL_MODEL, &inking);
		scene.set_print(
			self.puppet.node,
			PrintTarget::Part("vm_trail".to_owned()),
			super::print::smear(),
		);
	}

	/// Prints the arms in `spot` from now on.
	pub fn ink(&mut self, scene: &Scene, spot: Rgb) {
		if self.spot != spot {
			self.spot = spot;
			self.print(scene);
		}
	}

	/// Shows `pose`, with the weapon of a slot of `archetype` in hand, shaken
	/// by `shake`, eased over the next `seconds`.
	pub fn show(
		&mut self,
		scene: &Scene,
		archetype: Archetype,
		pose: &Pose,
		counts: Counts,
		shake: Shake,
		seconds: f32,
	) {
		let placed = place(archetype, pose);
		let puppet = &mut self.puppet;
		for (part, visible) in visibility(archetype, pose) {
			puppet.visible(scene, part, visible);
		}
		// A chamber or a notch is dark while it is spent and lights again
		// when the drum is reloaded or the dive comes back. Both weapons
		// keep their count whether or not they are in hand, and a target is
		// named on its own part: the two meshes name their targets alike.
		// A drum a reload has put home is lit already: the rules fill it as
		// the reload ends.
		let chambers = if pose.drum.loaded {
			Counts::FULL.chambers()
		} else {
			counts.chambers()
		};
		for (index, target) in CHAMBER_TARGETS.iter().enumerate() {
			puppet.morph(scene, CHAMBERS, target, chambers[index]);
		}
		let notches = counts.notches();
		for (index, target) in NOTCH_TARGETS.iter().enumerate() {
			puppet.morph(scene, NOTCHES, target, notches[index]);
		}
		// The shake turns the whole view about the eye, by at most a few
		// tenths of a degree.
		let angle =
			super::juice::pixels_to_angle(super::juice::MAX_SHAKE_PIXELS, 800.0, VIEWMODEL_FOV);
		let shaken = view_turn(shake.x * angle, shake.y * angle, shake.roll * angle);
		puppet.offset(
			scene,
			"viewmodel",
			Frame::turned(shaken).transform(),
			seconds,
		);
		puppet.offset(scene, "vm_right", placed.arm.transform(), seconds);
		puppet.offset(
			scene,
			"vm_wrist_r",
			Frame::turned(placed.wrist).transform(),
			seconds,
		);
		let spin = axis_angle([1.0, 0.0, 0.0], pose.arm.spin);
		puppet.offset(scene, "vm_spin", Frame::turned(spin).transform(), seconds);
		if let Some(weapon) = weapon_part(archetype) {
			puppet.offset(scene, weapon, held(hold(archetype)).transform(), seconds);
		}
		puppet.offset(scene, "pistol_cylinder", placed.drum.transform(), seconds);
		puppet.morph(scene, "pistol", "crane", pose.drum.crane);
		if let Some(frame) = placed.left {
			puppet.offset(scene, "vm_left", frame.transform(), seconds);
			puppet.morph(
				scene,
				"arm_l",
				"open",
				pose.left.map_or(0.0, |left| left.open),
			);
		}
		self.trail(scene, &placed, pose.trail, seconds);
	}

	/// A heavy swing's trail: an arc about the elbow in the plane the head
	/// sweeps, its bright end at the head.
	fn trail(&mut self, scene: &Scene, placed: &Placed, brightness: f32, seconds: f32) {
		let puppet = &mut self.puppet;
		if brightness <= 0.01 {
			return;
		}
		let reach = sub(placed.head, placed.elbow);
		let radius = reach[0].hypot(reach[2]).max(0.05);
		// The arc's head is at 120 degrees round from its tail.
		let head_angle = (-reach[2]).atan2(reach[0]);
		let arc = Frame {
			at: [placed.elbow[0], placed.head[1], placed.elbow[2]],
			turn: axis_angle([0.0, 1.0, 0.0], head_angle - 120_f32.to_radians()),
			size: radius,
		};
		puppet.offset(scene, "vm_trail", arc.transform(), seconds);
		puppet.material(scene, "vm_trail", glow(brightness));
	}

	/// Takes the arms out of `scene`.
	pub fn remove(&self, scene: &Scene) {
		self.puppet.remove(scene);
	}
}

/// Soul light at `brightness`, from 0 to 1.
pub fn glow(brightness: f32) -> MaterialOverride {
	MaterialOverride {
		color: Some([SOUL[0], SOUL[1], SOUL[2], 1.0]),
		opacity: Some(brightness.clamp(0.0, 1.0)),
		..MaterialOverride::default()
	}
}

#[cfg(test)]
mod tests {
	use reapers_rules::WeaponKind;

	use super::*;
	use crate::render::arms::Cut;
	use crate::render::arms::ViewAction;
	use crate::render::arms::flowing;
	use crate::render::arms::manner;
	use crate::render::arms::pose;

	/// The slots whose weapon is held, with the scythe in the heavy one.
	const HELD: [Archetype; 3] = [Archetype::Gun, Archetype::Blade, Archetype::Heavy];

	/// `action`'s pose `since` seconds in, for a slot of `archetype`.
	fn posed(archetype: Archetype, action: ViewAction, since: f32) -> Pose {
		pose(manner(archetype, WeaponKind::Scythe), action, since, 0.0)
	}

	/// How high `point` is in the view, from -1 at its bottom edge to 1 at
	/// its top.
	fn height(point: Point) -> f32 {
		point[1] / (-point[2] * (VIEWMODEL_FOV / 2.0).tan())
	}

	/// Where `point` is drawn on a phone held upright, 390 by 844 points, in
	/// points from its top left.
	fn on_phone(point: Point) -> (f32, f32) {
		let per = 422.0 / (VIEWMODEL_FOV / 2.0).tan();
		(
			195.0 + per * point[0] / -point[2],
			422.0 - per * point[1] / -point[2],
		)
	}

	/// The sight on a phone held upright, and how far round it the arms stay
	/// clear (the art bible, §6.5).
	const SIGHT: (f32, f32) = (195.0, 422.0);
	const CLEAR: f32 = 60.0;

	/// Where the pistol's grip and muzzle are drawn on the phone for `pose`.
	fn pistol(pose: &Pose) -> [(f32, f32); 2] {
		let placed = place(Archetype::Gun, pose);
		[on_phone(placed.grip), on_phone(placed.muzzle)]
	}

	/// The pistol `seconds` from a first shot, with a second shot fired
	/// `second` seconds after it, if any, and the arms at rest before both.
	fn shooting(seconds: f32, second: Option<f32>) -> Pose {
		let manner = manner(Archetype::Gun, WeaponKind::Scythe);
		let rest = Cut {
			from: ViewAction::Idle,
			played: 1.0,
		};
		match second {
			_ if seconds < 0.0 => flowing(manner, ViewAction::Idle, 1.0, 0.0, None, true),
			Some(second) if seconds >= second => {
				let cut = Cut {
					from: ViewAction::Fire,
					played: second,
				};
				flowing(
					manner,
					ViewAction::Fire,
					seconds - second,
					0.0,
					Some(cut),
					true,
				)
			}
			_ => flowing(manner, ViewAction::Fire, seconds, 0.0, Some(rest), true),
		}
	}

	/// One morph weight the rig sent: its part, target and weight.
	type Sent = (Option<String>, String, f32);

	/// Every morph weight the rig sent since the scene last flushed.
	fn morphs(scene: &Scene) -> Vec<Sent> {
		scene
			.take_ops()
			.into_iter()
			.filter_map(|op| {
				match op {
					leptoskit::scene3d::Op::SetMorphWeight {
						part,
						target,
						weight,
						..
					} => Some((part, target, weight)),
					_ => None,
				}
			})
			.collect()
	}

	/// The rig showing `archetype` at rest with `counts`, with what that sent.
	fn shown(
		rig: &mut ViewmodelRig,
		scene: &Scene,
		archetype: Archetype,
		counts: Counts,
	) -> Vec<Sent> {
		let rest = pose(
			manner(archetype, WeaponKind::Scythe),
			ViewAction::Idle,
			0.0,
			0.0,
		);
		rig.show(scene, archetype, &rest, counts, Shake::default(), 0.0);
		morphs(scene)
	}

	/// Asserts that showing the same counts again sent nothing.
	fn unchanged(sent: &[Sent]) {
		assert!(sent.is_empty(), "a count was sent again: {sent:?}");
	}

	#[test]
	fn every_chamber_and_notch_is_lit_until_its_round_or_dive_is_spent() {
		assert_eq!(Counts::FULL.chambers(), [0.0; 6]);
		assert_eq!(
			Counts {
				rounds: 4,
				..Counts::FULL
			}
			.chambers(),
			[1.0, 1.0, 0.0, 0.0, 0.0, 0.0]
		);
		assert_eq!(
			Counts {
				rounds: 0,
				..Counts::FULL
			}
			.chambers(),
			[1.0; 6]
		);
		// A count outside the drum's six cannot make a seventh chamber or
		// light one that does not exist.
		assert_eq!(
			Counts {
				rounds: 99,
				..Counts::FULL
			}
			.chambers(),
			[0.0; 6]
		);
		assert_eq!(
			Counts {
				rounds: -3,
				..Counts::FULL
			}
			.chambers(),
			[1.0; 6]
		);
		assert_eq!(Counts::FULL.notches(), [0.0; 3]);
		assert_eq!(
			Counts {
				dives: 1,
				..Counts::FULL
			}
			.notches(),
			[1.0, 1.0, 0.0]
		);
		assert_eq!(
			Counts {
				dives: 0,
				..Counts::FULL
			}
			.notches(),
			[1.0; 3]
		);
	}

	#[test]
	fn each_weapon_takes_its_own_count_on_its_own_part() {
		let scene = Scene::new(leptoskit::scene3d::SceneId(1));
		let mut rig = ViewmodelRig::spawn(&scene, crate::ink::LANTERN);
		scene.take_ops();
		// Three rounds left, two dives: the first three chambers and the
		// first notch are spent, each named on its own part.
		let loaded = Counts {
			rounds: 3,
			dives: 2,
		};
		let sent = shown(&mut rig, &scene, Archetype::Gun, loaded);
		let expected = [
			(Some("pistol_drum_chambers"), "spent_0", 1.0),
			(Some("pistol_drum_chambers"), "spent_1", 1.0),
			(Some("pistol_drum_chambers"), "spent_2", 1.0),
			(Some("pistol_drum_chambers"), "spent_3", 0.0),
			(Some("pistol_drum_chambers"), "spent_4", 0.0),
			(Some("pistol_drum_chambers"), "spent_5", 0.0),
			(Some("knife_notches"), "spent_0", 1.0),
			(Some("knife_notches"), "spent_1", 0.0),
			(Some("knife_notches"), "spent_2", 0.0),
			// The pistol's crane, shut.
			(Some("pistol"), "crane", 0.0),
		];
		assert_eq!(sent.len(), expected.len());
		for (sent, expected) in sent.iter().zip(expected) {
			assert_eq!(sent.0.as_deref(), expected.0);
			assert_eq!(sent.1, expected.1);
			assert_eq!(sent.2, expected.2);
		}
		// Shown again with the same counts, nothing is sent.
		unchanged(&shown(&mut rig, &scene, Archetype::Gun, loaded));
		// A shot puts out one chamber, and only that one.
		let fired = Counts {
			rounds: 2,
			dives: 2,
		};
		assert_eq!(
			shown(&mut rig, &scene, Archetype::Gun, fired),
			[(
				Some("pistol_drum_chambers".to_owned()),
				"spent_3".to_owned(),
				1.0
			)]
		);
		// The knife in hand still carries its own count; switching back
		// needs nothing resent, and the pistol's count is still its own.
		unchanged(&shown(&mut rig, &scene, Archetype::Blade, fired));
		let dived = Counts {
			rounds: 2,
			dives: 1,
		};
		assert_eq!(
			shown(&mut rig, &scene, Archetype::Blade, dived),
			[(Some("knife_notches".to_owned()), "spent_1".to_owned(), 1.0)]
		);
		unchanged(&shown(&mut rig, &scene, Archetype::Gun, dived));
		// The reload lights the whole drum again, and each dive that
		// comes back lights its notch, in order.
		let full = Counts {
			rounds: 6,
			dives: 3,
		};
		let lit = shown(&mut rig, &scene, Archetype::Gun, full);
		assert_eq!(lit.len(), 6, "four spent chambers and two notches");
		assert!(lit.iter().all(|(_, _, weight)| *weight == 0.0));
		unchanged(&shown(&mut rig, &scene, Archetype::Gun, full));
	}

	#[test]
	fn the_pistol_rests_in_the_frame_and_kicks_clear_of_the_sight() {
		let at_rest = posed(Archetype::Gun, ViewAction::Idle, 0.0);
		let [grip, muzzle] = pistol(&at_rest);
		// The hand is near where the bible's proof has it, about (300, 640),
		// above FIRE, and the muzzle near its (232, 574), low and right of the
		// sight. The barrel is seen from its side, drawn at least 45 pt long,
		// not end on, where it hides behind the drum.
		assert!(
			(grip.0 - 300.0).hypot(grip.1 - 640.0) < 30.0,
			"the grip rests at {grip:?}"
		);
		assert!(
			(muzzle.0 - 232.0).hypot(muzzle.1 - 574.0) < 35.0,
			"the muzzle rests at {muzzle:?}"
		);
		let placed = place(Archetype::Gun, &at_rest);
		let back = on_phone(placed.weapon.point([0.0, MUZZLE[1], 0.064]));
		let length = (back.0 - muzzle.0).hypot(back.1 - muzzle.1);
		assert!(length > 45.0, "the barrel is drawn {length} pt long");
		// At rest, at the height of a kick, and of a second fired as the first
		// recovers, and everywhere between, the hand and the whole barrel as
		// it is drawn are in the frame, clear of the sight's circle and right
		// of the column under it, x 175 to 215. (The rules fire the pistol no
		// faster than every 0.3 s, by when a kick is over: only a bench stacks
		// two.)
		for second in [None, Some(0.09)] {
			for step in 0..=400 {
				let seconds = step as f32 / 1000.0;
				let placed = place(Archetype::Gun, &shooting(seconds, second));
				let drawn = barrel()
					.into_iter()
					.map(|point| ("barrel", placed.weapon.point(point)))
					.chain([("grip", placed.grip)]);
				for (part, point) in drawn {
					let point = on_phone(point);
					let from_sight = (point.0 - SIGHT.0).hypot(point.1 - SIGHT.1);
					assert!(
						from_sight > CLEAR,
						"{seconds} s in ({second:?}) the {part} is {from_sight} pt from the sight"
					);
					assert!(
						point.0 > 215.0 && point.0 < 390.0 && point.1 > 0.0 && point.1 < 844.0,
						"{seconds} s in ({second:?}) the {part} is at {point:?}"
					);
				}
			}
		}
	}

	/// The weapon and the hand are drawn where the HUD leaves them room: every
	/// weapon's grip at rest, and the whole of the pistol through a shot, is in
	/// the hand's part of the view, which no word and no control stands in.
	#[test]
	fn the_hand_is_drawn_where_the_hud_leaves_it_room() {
		let held = |point: (f32, f32)| {
			crate::hunt::layout::HAND.holds((point.0.into(), point.1.into()), (390.0, 844.0))
		};
		for archetype in HELD {
			let placed = place(archetype, &posed(archetype, ViewAction::Idle, 0.0));
			let grip = on_phone(placed.grip);
			assert!(held(grip), "{archetype:?}'s grip rests at {grip:?}");
		}
		for step in 0..=400 {
			let seconds = step as f32 / 1000.0;
			let placed = place(Archetype::Gun, &shooting(seconds, None));
			let drawn = barrel().into_iter().map(|point| placed.weapon.point(point));
			for point in drawn.chain([placed.grip]).map(on_phone) {
				assert!(held(point), "{seconds} s in, the pistol is at {point:?}");
			}
		}
	}

	/// Points round the pistol's barrel as its model is built
	/// (`art/blender/viewmodel_parts/grave_pistol.py`), in the pistol's own
	/// frame: the rim of its flared mouth, the teeth round the bore, and the
	/// bands along it.
	fn barrel() -> Vec<Point> {
		let bore = MUZZLE[1];
		let rings = [
			(0.0162, 0.236),
			(0.0155, 0.2385),
			(0.0128, 0.241),
			(0.0139, 0.19),
			(0.0139, 0.128),
			(0.0139, 0.072),
		];
		(0..16)
			.flat_map(|step| {
				let angle = step as f32 / 16.0 * std::f32::consts::TAU;
				rings.map(|(radius, along)| {
					[radius * angle.cos(), bore + radius * angle.sin(), along]
				})
			})
			.collect()
	}

	#[test]
	fn a_shot_moves_the_pistol_without_a_jump_at_sixty_and_a_hundred_and_twenty_frames() {
		// From rest, through a shot, a second fired in its recovery and back to
		// rest. The kick snaps up on each shot's own frame, the sixtieth of a
		// second the burst and the smear print over (the art bible, §11.4),
		// shown in one step at sixty frames a second and two at a hundred and
		// twenty: that is the kick, and no more. Every other step halves when
		// the frame does, so nothing else jumps.
		let steps = |rate: f32, second: Option<f32>| {
			let frames = (0.55 * rate) as i32;
			let shots = [Some(0.0), second];
			let (mut snap, mut flow) = (0.0_f32, 0.0_f32);
			for frame in 0..frames {
				let at = |frame: i32| frame as f32 / rate - 0.05;
				let [grip, muzzle] = pistol(&shooting(at(frame), second));
				let [grip_next, muzzle_next] = pistol(&shooting(at(frame + 1), second));
				let step = (muzzle_next.0 - muzzle.0)
					.hypot(muzzle_next.1 - muzzle.1)
					.max((grip_next.0 - grip.0).hypot(grip_next.1 - grip.1));
				// A step onto a frame inside the shot's own sixtieth of a
				// second, as the seam samples it (a frame on, so never on the
				// shot itself).
				let fired = shots.iter().flatten().any(|shot| {
					let shot = shot + 1.0e-4;
					at(frame + 1) > shot && at(frame + 1) <= shot + 1.0 / 60.0
				});
				if fired {
					snap = snap.max(step);
				} else {
					flow = flow.max(step);
				}
			}
			(snap, flow)
		};
		for second in [None, Some(0.05), Some(0.09)] {
			let (snap, sixty) = steps(60.0, second);
			let (_, hundred_and_twenty) = steps(120.0, second);
			// About 55 pt: nearly the whole kick, which the smear spans.
			assert!(
				(30.0..70.0).contains(&snap),
				"{second:?}: the kick snaps {snap} pt"
			);
			assert!(sixty < 30.0, "{second:?}: a {sixty} pt step at 60 fps");
			assert!(
				hundred_and_twenty < 0.7 * sixty,
				"{second:?}: {hundred_and_twenty} pt at 120 fps against {sixty} at 60"
			);
		}
	}

	#[test]
	fn the_reload_happens_where_it_is_seen() {
		// From the moment the old drum starts to fall until the new one is
		// home and the hand has let go, the pistol and the hand carrying the
		// spare drum are in the frame.
		for step in 25..=78 {
			let share = step as f32 / 100.0;
			let since = share * crate::render::arms::RELOAD_SECONDS;
			let placed = place(
				Archetype::Gun,
				&posed(Archetype::Gun, ViewAction::Reload, since),
			);
			let left = placed.left.expect("the left hand is up");
			for (part, point) in [
				("grip", placed.grip),
				("muzzle", placed.muzzle),
				("left hand", left.at),
			] {
				assert!(
					(-0.95..0.5).contains(&height(point)),
					"at {share} the {part} is at {}",
					height(point)
				);
			}
		}
	}

	#[test]
	fn the_new_drum_is_carried_on_the_pin_to_where_the_pistols_own_turns() {
		// From when the hand has brought it across until the crane is shut,
		// it is in line with the pin; and the frame it is let go in is the
		// frame the pistol's own drum shows in again.
		for tick in 34..=74 {
			let since = tick as f32 / crate::render::arms::TICKS_PER_SECOND;
			let pose = posed(Archetype::Gun, ViewAction::Reload, since);
			let placed = place(Archetype::Gun, &pose);
			let palm = placed.left.unwrap().point(PALM);
			let pin = placed.weapon.point(on_crane(&pose.drum).at);
			assert!(
				super::super::turn::length(sub(palm, pin)) < 1.0e-3,
				"at {tick} the drum is at {palm:?}, its pin at {pin:?}"
			);
		}
		let shut = crate::render::arms::RELOAD_SECONDS * crate::render::arms::SHUT_TICK / 84.0;
		let drum = posed(Archetype::Gun, ViewAction::Reload, shut).drum;
		let home = on_crane(&drum).at;
		assert!(
			super::super::turn::length(sub(home, DRUM)) < 1.0e-5,
			"{home:?}"
		);
	}

	#[test]
	fn the_spent_drum_falls_out_of_the_view_tumbling() {
		use crate::render::arms::EJECT_TICK;
		let at = |tick: f32| {
			let since = tick / crate::render::arms::TICKS_PER_SECOND;
			let pose = posed(Archetype::Gun, ViewAction::Reload, since);
			let placed = place(Archetype::Gun, &pose);
			let middle = placed.weapon.point(add(placed.drum.at, DRUM));
			(height(middle), placed.drum.turn)
		};
		let mut last = at(EJECT_TICK);
		let mut dropped = 0.0;
		for tick in 11..19 {
			let now = at(tick as f32);
			assert!(now.0 < last.0, "it falls at {tick}");
			assert!(last.0 - now.0 > dropped, "faster and faster, at {tick}");
			assert_ne!(now.1, last.1, "it tumbles at {tick}");
			dropped = (last.0 - now.0).max(dropped * 0.9);
			last = now;
		}
		// Gone once it is out of the view's bottom.
		assert!(at(19.0).0 < -1.0, "{}", at(19.0).0);
	}

	#[test]
	fn a_stab_points_at_the_sight_from_a_side_of_its_own() {
		use crate::render::arms::STAB_KINDS;
		use crate::render::arms::STAB_SECONDS;
		let landed: Vec<[(f32, f32); 2]> = (0..STAB_KINDS)
			.map(|nth| {
				let stab = ViewAction::Stab { nth, dived: true };
				let weapon = place(
					Archetype::Blade,
					&posed(Archetype::Blade, stab, STAB_SECONDS),
				)
				.weapon;
				[on_phone(weapon.at), on_phone(weapon.point(KNIFE_TIP))]
			})
			.collect();
		for (nth, [grip, tip]) in landed.iter().enumerate() {
			let from_sight = (tip.0 - SIGHT.0).hypot(tip.1 - SIGHT.1);
			assert!(
				(40.0..180.0).contains(&from_sight),
				"stab {nth} lands {from_sight} pt from the sight"
			);
			let blade = (tip.0 - grip.0).hypot(tip.1 - grip.1);
			assert!(blade > 90.0, "stab {nth}'s blade is drawn {blade} pt long");
			assert!(
				tip.0 > 0.0 && tip.0 < 390.0 && grip.0 > 0.0 && grip.0 < 390.0,
				"stab {nth} lands off the view"
			);
			// The next one's blade comes in at another angle.
			let [next_grip, next_tip] = landed[(nth + 1) % landed.len()];
			let angle = |grip: (f32, f32), tip: (f32, f32)| (tip.1 - grip.1).atan2(tip.0 - grip.0);
			let between = (angle(*grip, *tip) - angle(next_grip, next_tip))
				.abs()
				.to_degrees();
			assert!(
				between > 30.0,
				"stab {nth} and the next are {between}° apart"
			);
		}
	}

	#[test]
	fn the_scythe_is_over_the_middle_when_it_lands() {
		// A phone held upright, about 390 by 844 points.
		let aspect = 390.0 / 844.0;
		let landing = crate::render::arms::CONTACT;
		// A swing lands at its contact; one struck at once lands on the press.
		for (action, since) in [
			(ViewAction::Swing { dived: false }, landing),
			(ViewAction::Swing { dived: true }, landing),
			(ViewAction::Strike, 0.0),
		] {
			let pose = posed(Archetype::Heavy, action, since);
			let head = place(Archetype::Heavy, &pose).head;
			let across = head[0] / (-head[2] * (VIEWMODEL_FOV / 2.0).tan() * aspect);
			assert!(
				across.abs() < 0.6,
				"{action:?}: the head is {across} across"
			);
			assert!(
				height(head).abs() < 0.6,
				"{action:?}: the head is {} up",
				height(head)
			);
			assert!(
				pose.trail > 0.9,
				"{action:?}: the trail is {} bright",
				pose.trail
			);
		}
	}

	#[test]
	fn a_parry_brings_every_weapon_up_and_in() {
		// On an upright phone, about 390 by 844 points.
		let aspect = 390.0 / 844.0;
		let across = |point: Point| point[0] / (-point[2] * (VIEWMODEL_FOV / 2.0).tan() * aspect);
		for weapon in HELD {
			let rest = place(weapon, &posed(weapon, ViewAction::Idle, 0.0)).grip;
			for since in [0.1, 0.15, 0.2] {
				let held = place(weapon, &posed(weapon, ViewAction::Parry, since)).grip;
				assert!(
					across(held).abs() < 0.5 && height(held) > height(rest),
					"{weapon:?} parries at {:.2}, {:.2}, from {:.2}, {:.2} at rest",
					across(held),
					height(held),
					across(rest),
					height(rest)
				);
			}
		}
	}
}
