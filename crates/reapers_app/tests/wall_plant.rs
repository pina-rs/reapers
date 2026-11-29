//! The wall plant in a real hunt: the rules' measured face, through the
//! game's own sim and rig, held against the transforms the rig actually
//! sends the host, and a proof sheet of what it looks like.
//!
//! The proof needs no GPU and runs with the rest of the suite. A seeded
//! hunt in a drawn room bolts at the far wall; its poses are replayed
//! through [`HuskRig`] a frame at a time, and every frame keeps what the
//! rig asked the host to draw: the root's place, the lift's lean and
//! squash, and each fore limb's named part offset. The front of the planted
//! sole is composed from those, in the host's own order, with the model's
//! authored sole point for the limb. It is not read back from the gait, so
//! a dropped, misnamed or misrouted limb offset moves the composed sole
//! away from the rules' contact.
//!
//! What is measured is the target the rig asks the host to ease to, not
//! the host's pose between two targets: a limb offset carries a duration,
//! and the host may be partway through the previous one on a display frame.
//! The root and the lift are sent at once. The test proves that the
//! requested target puts the model's sole on the measured face, at the
//! contact's height, on the body's own patch of the wall; the host's
//! interpolation between ticks is its own.
//!
//! The sole's point is the model's authored front-of-sole
//! ([`Brace`]), the point the brace is built around, composed through the
//! frame's own transforms. The test does not assert that a triangle of the
//! sole mesh touches the wall, nor how the host eases a limb between two
//! guest ticks.
//!
//! A nonzero scene origin is exercised as well: the platform may draw the
//! room from the phone's own place, so the same hunt replayed at an origin
//! must compose the same sole in the hunt's frame. A frozen husk given a
//! pose with no wall must not ask for a new reach.
//!
//! The sheet draws the same frames through `leptoskit_3d`, from the hunt's
//! eye, the side and the wall, and puts an ordinary floor leap beside them:
//!
//! ```sh
//! REAPERS_WALL_PROOF=/tmp/reapers-wall cargo test -p reapers_app \
//!   --test wall_plant -- --ignored --nocapture
//! ```
//!
//! It is ignored because a normal test run should not need a GPU.

#![cfg(not(target_arch = "wasm32"))]
#![recursion_limit = "256"]

use std::collections::BTreeMap;
use std::sync::Arc;

use leptoskit_3d::Asset;
use leptoskit_3d::AssetId;
use leptoskit_3d::NodeId;
use leptoskit_3d::Op;
use leptoskit_3d::Renderer;
use leptoskit_3d::SceneId;
use leptoskit_3d::Transform;
use leptoskit_3d::client::Scene;
use reapers_app::hunt::arena::HUNT_FOV;
use reapers_app::render::camera::look_at;
use reapers_app::render::camera::rotate;
use reapers_app::render::gait::Brace;
use reapers_app::render::gait::Limb;
use reapers_app::render::gait::LimbKind;
use reapers_app::render::gait::build;
use reapers_app::render::husk::HuskMood;
use reapers_app::render::husk::HuskRig;
use reapers_app::render::reaction::HuskPlight;
use reapers_app::render::scene::light_hunt;
use reapers_rules::Aim;
use reapers_rules::Difficulty;
use reapers_rules::HuntInput;
use reapers_rules::HuntLoadout;
use reapers_rules::HuntPlan;
use reapers_rules::HuntSim;
use reapers_rules::HuntStats;
use reapers_rules::HuskMotionState;
use reapers_rules::HuskPose;
use reapers_rules::Nft;
use reapers_rules::Rarity;
use reapers_rules::ReaperClass;
use reapers_rules::RoomCell;
use reapers_rules::RoomGrid;
use reapers_rules::Temper;
use reapers_rules::Vec3;
use reapers_rules::Vessel;
use reapers_rules::WallContact;
use reapers_rules::Weapon;
use reapers_rules::market_listings;

/// The walkers a measured wall is planted on.
const WALKERS: [Vessel; 4] = [Vessel::Ape, Vessel::Penguin, Vessel::Llama, Vessel::Robot];

/// The seed of every hunt here: the first that bolts at the wall for all
/// four walkers.
const SEED: i64 = 0;

/// The hunt's floor, below the eye.
const FLOOR: f64 = -1.45;

/// A place in the scene's space that is not its origin, as a platform's
/// own view of the room gives it: the origin never changes where the sole
/// is in the hunt's frame.
const OFF_ORIGIN: [f32; 3] = [3.25, 0.4, -1.75];

/// How far off the body's middle a measured contact may sit before its side
/// chooses the planted foot. Nearer than this the contact is square, and
/// either fore foot may take it.
const CONTACT_SIDE: f64 = 0.01;

/// An 8 m square of drawn floor, walled on every side. The player stands
/// two metres in from the near edge, and the far wall is four metres ahead:
/// room for a husk to keep its distance and still run at the face.
fn room() -> RoomGrid {
	let (width, depth) = (80_u8, 80_u8);
	let mut cells = vec![RoomCell::walkable(0).byte(); usize::from(width) * usize::from(depth)];
	for z in 0..depth {
		for x in 0..width {
			let edge = x == 0 || x == width - 1 || z == 0 || z == 60;
			if edge {
				cells[usize::from(z) * usize::from(width) + usize::from(x)] = RoomCell::WALL.byte();
			}
		}
	}
	RoomGrid::new(145, 0, 0, width, depth, 40, 20, vec![0], cells)
}

fn stats() -> HuntStats {
	HuntStats::derive(
		&HuntLoadout::new(
			ReaperClass::Harvester,
			1,
			Weapon::new(ReaperClass::Harvester.weapon(), Temper::Shrouded),
		),
		1.0,
	)
	.unwrap()
}

fn hunt(vessel: Vessel) -> HuntSim {
	HuntSim::new(
		SEED,
		vessel,
		Rarity::Common,
		Rarity::Common.ward(),
		&stats(),
		HuntPlan {
			room: Some(room()),
			..HuntPlan::new(0, 6000)
		},
		Difficulty::Normal,
	)
	.unwrap()
}

fn idle() -> HuntInput {
	HuntInput::new(Aim::AHEAD, 0)
}

/// One edition of `vessel` to dress the husk in.
fn edition(vessel: Vessel) -> Nft {
	market_listings()
		.into_iter()
		.find(|nft| nft.collection.vessel() == vessel)
		.unwrap()
}

/// Everything the hunt did from its first tick until the husk has stood up
/// after the landing: the poses the view was given, tick by tick.
fn play(vessel: Vessel) -> Vec<HuskPose> {
	let mut sim = hunt(vessel);
	let mut frames = Vec::new();
	let mut walled = false;
	for _ in 0..6000 {
		sim.step(&idle());
		let pose = sim.pose();
		frames.push(pose);
		if pose.wall.is_some() {
			walled = true;
		}
		if walled
			&& pose
				.locomotion
				.is_some_and(|locomotion| locomotion.state == HuskMotionState::Recover)
			&& frames.len() > 6
		{
			break;
		}
	}
	frames
}

/// The front of one fore limb's sole, in the hunt's own frame, as one
/// frame asked the host to draw it.
#[derive(Clone, Debug)]
struct Sole {
	/// The limb's slot in its [`Build`](reapers_app::render::gait::Build).
	slot: usize,
	/// The limb's pivot in the model.
	part: &'static str,
	/// 1 for the creature's left fore limb, −1 for its right.
	side: f64,
	at: Vec3,
	/// Whether the rig has named this limb in an offset by this frame.
	targeted: bool,
}

impl Sole {
	/// How far this sole is from a point of the hunt's frame.
	fn distance(&self, point: Vec3) -> f64 {
		(self.at - point).length()
	}
}

/// One replayed frame: the rules' pose, and the model's fore soles where
/// the frame's own transforms put them.
#[derive(Clone, Debug)]
struct Drawn {
	pose: HuskPose,
	soles: Vec<Sole>,
	/// How long the frame asked the host to ease a fore limb to its target
	/// over, when it sent one. The proof composes the target, not the
	/// host's in-between pose.
	eased: Option<f32>,
	/// The limb parts this frame sent an offset for, by name.
	sent: Vec<&'static str>,
}

/// Where a model's own point is drawn under `transform`: scaled, turned,
/// then moved, as the host applies it.
fn mapped(transform: &Transform, point: [f32; 3]) -> [f32; 3] {
	let scaled = [0, 1, 2].map(|axis| point[axis] * transform.scale[axis]);
	let turned = rotate(transform.rotation, scaled);
	[0, 1, 2].map(|axis| turned[axis] + transform.translation[axis])
}

/// Where the front of `limb`'s sole is drawn on one frame: its model point
/// turned about the limb's pivot by the named part offset the rig last
/// sent, then through the lift and the root, and back into the hunt's
/// frame through the scene's origin.
fn sole(
	limb: &Limb,
	brace: &Brace,
	root: &Transform,
	lift: &Transform,
	parts: &BTreeMap<String, Transform>,
	origin: [f32; 3],
) -> Vec3 {
	let side = limb.side;
	let hip = [
		(brace.hip[0] * side) as f32,
		brace.hip[1] as f32,
		brace.hip[2] as f32,
	];
	let toe = [
		(brace.toe[0] * side) as f32,
		brace.toe[1] as f32,
		brace.toe[2] as f32,
	];
	let offset = parts.get(limb.part).copied().unwrap_or(Transform::IDENTITY);
	let turned = mapped(&offset, [toe[0] - hip[0], toe[1] - hip[1], toe[2] - hip[2]]);
	let point = [hip[0] + turned[0], hip[1] + turned[1], hip[2] + turned[2]];
	let scene = mapped(root, mapped(lift, point));
	// The scene's z is the hunt's −z, and the root is placed from the scene's
	// origin: take the origin back out before turning the point round.
	Vec3::new(
		f64::from(scene[0] - origin[0]),
		f64::from(scene[1] - origin[1]),
		-f64::from(scene[2] - origin[2]),
	)
}

/// Replays `poses` through a husk's rig, a sixtieth of a second a frame,
/// and keeps the model's fore soles as the transforms it sent put them.
fn draw(vessel: Vessel, poses: &[HuskPose], origin: [f32; 3]) -> Vec<Drawn> {
	let scene = Scene::new(SceneId(0x4A11));
	let mut rig = HuskRig::spawn(&scene, vessel, &edition(vessel));
	rig.set_origin(origin);
	let lift = scene
		.take_ops()
		.iter()
		.find_map(|op| {
			match op {
				Op::Spawn {
					node,
					parent: Some(parent),
					..
				} if *node == rig.body => Some(*parent),
				_ => None,
			}
		})
		.expect("the body hangs from the lift");
	let build = build(vessel).expect("a walker has a build");
	let brace = build.brace;
	let mut root = Transform::IDENTITY;
	let mut lifted = Transform::IDENTITY;
	let mut parts: BTreeMap<String, Transform> = BTreeMap::new();
	let mut drawn = Vec::with_capacity(poses.len());
	for pose in poses {
		rig.place(pose);
		rig.animate(
			&scene,
			1.0 / 60.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		let ops = scene.take_ops();
		let mut eased = None;
		let mut sent = Vec::new();
		for op in &ops {
			match op {
				Op::SetTransform { node, transform } if *node == rig.root => root = *transform,
				Op::SetTransform { node, transform } if *node == lift => lifted = *transform,
				Op::SetPartOffset {
					part,
					offset,
					seconds,
					..
				} => {
					parts.insert(part.clone(), *offset);
					if let Some(limb) = build.limbs.iter().find(|limb| limb.part == part) {
						sent.push(limb.part);
						if limb.kind == LimbKind::Fore {
							eased = Some(*seconds);
						}
					}
				}
				_ => {}
			}
		}
		let soles = build
			.limbs
			.iter()
			.enumerate()
			.filter(|(_, limb)| limb.kind == LimbKind::Fore)
			.map(|(slot, limb)| {
				Sole {
					slot,
					part: limb.part,
					side: limb.side,
					targeted: parts.contains_key(limb.part),
					at: sole(
						limb,
						brace
							.as_ref()
							.expect("a walker with a fore foot has a brace"),
						&root,
						&lifted,
						&parts,
						origin,
					),
				}
			})
			.collect();
		drawn.push(Drawn {
			pose: *pose,
			soles,
			eased,
			sent,
		});
	}
	drawn
}

/// The sole the rules' contact is on: the one on the contact's side, or,
/// for a contact square at the body's middle, the one nearest it. Answers
/// it with the other fore sole too.
fn planted_sole<'a>(soles: &'a [Sole], pose: &HuskPose, wall: WallContact) -> (&'a Sole, &'a Sole) {
	let lateral = (wall.point - pose.position).dot(pose.left()) / pose.scale.max(1e-6);
	let side = lateral.abs() > CONTACT_SIDE;
	let nearest = || {
		soles
			.iter()
			.min_by(|one, other| {
				one.distance(wall.point)
					.total_cmp(&other.distance(wall.point))
			})
			.expect("a walker has a fore foot")
	};
	let planted = if side {
		soles
			.iter()
			.find(|sole| (sole.side - lateral.signum()).abs() < 0.5)
			.unwrap_or_else(nearest)
	} else {
		nearest()
	};
	let other = soles
		.iter()
		.find(|sole| sole.slot != planted.slot)
		.expect("a walker has two fore feet");
	(planted, other)
}

/// The fore foot the final wall Crouch plants, from the pose the rules gave:
/// the contact's side, or the nearer foot when the contact is square.
fn planted_part(drawn: &[Drawn]) -> &'static str {
	let frame = drawn
		.iter()
		.rfind(|frame| {
			frame.pose.wall.is_some()
				&& frame
					.pose
					.locomotion
					.is_some_and(|locomotion| locomotion.state == HuskMotionState::Crouch)
		})
		.expect("the hunt braced on the wall");
	let wall = frame.pose.wall.expect("the last brace has a wall");
	planted_sole(&frame.soles, &frame.pose, wall).0.part
}

/// A hunt in the open, with no room to plant on.
fn open_frames(vessel: Vessel) -> Vec<HuskPose> {
	let mut sim = HuntSim::open(
		SEED,
		vessel,
		Rarity::Common,
		Rarity::Common.ward(),
		&stats(),
	);
	let mut frames = Vec::new();
	for _ in 0..1200 {
		sim.step(&idle());
		frames.push(sim.pose());
		if sim.is_over() {
			break;
		}
	}
	frames
}

/// A leap off the floor, in the stages the rig draws: gather, flight along
/// a real arc, landing and standing up.
fn leap(vessel: Vessel, metres: f64, heading: f64) -> Vec<HuskPose> {
	let centre = FLOOR + vessel.half_height();
	let mut frames = Vec::new();
	let mut add = |state, fraction, height, leaping| {
		frames.push(HuskPose {
			leaping,
			ground: Some(FLOOR),
			locomotion: Some(reapers_rules::HuskLocomotion {
				state,
				state_fraction: fraction,
				support_height: FLOOR,
				next_foothold: None,
			}),
			..HuskPose::new(vessel, Vec3::new(0.0, height, metres), heading)
		});
	};
	for step in 0..10 {
		add(
			HuskMotionState::Crouch,
			f64::from(step) / 9.0,
			centre,
			false,
		);
	}
	for step in 0..40 {
		let fraction = f64::from(step) / 39.0;
		let arc = 4.0 * 0.33 * fraction * (1.0 - fraction);
		add(HuskMotionState::Air, fraction, centre + arc, true);
	}
	for step in 0..8 {
		add(HuskMotionState::Land, f64::from(step) / 7.0, centre, false);
	}
	for step in 0..12 {
		add(
			HuskMotionState::Recover,
			f64::from(step) / 11.0,
			centre,
			false,
		);
	}
	frames
}

#[test]
#[allow(
	clippy::too_many_lines,
	reason = "one encounter, held against every transform the rig sends"
)]
fn a_real_hunt_puts_the_planted_sole_on_the_measured_wall() {
	for vessel in WALKERS {
		let poses = play(vessel);
		let drawn = draw(vessel, &poses, [0.0; 3]);
		assert!(
			drawn.iter().any(|frame| frame.pose.wall.is_some()),
			"{vessel:?} never found the wall"
		);

		// A plant exists only while the body runs at the face or braces on
		// it.
		for frame in &drawn {
			if frame.pose.wall.is_some() {
				let state = frame.pose.locomotion.map(|locomotion| locomotion.state);
				assert!(
					matches!(state, Some(HuskMotionState::Run | HuskMotionState::Crouch)),
					"{vessel:?}: a plant in {state:?}"
				);
			}
			// One part carries one limb's swing: two offsets to the same
			// part would silently overwrite the first, a misroute however
			// the numbers are arranged.
			let mut sent = frame.sent.clone();
			sent.sort_unstable();
			let count = sent.len();
			sent.dedup();
			assert_eq!(
				sent.len(),
				count,
				"{vessel:?}: one part was sent two limb offsets"
			);
		}

		// Every wall Crouch draws the near sole, and the last one is chosen
		// from the pose the rules gave, not from a frame that happened to
		// report a toe.
		let crouches: Vec<usize> = drawn
			.iter()
			.enumerate()
			.filter(|(_, frame)| {
				frame.pose.wall.is_some()
					&& frame
						.pose
						.locomotion
						.is_some_and(|locomotion| locomotion.state == HuskMotionState::Crouch)
			})
			.map(|(at, _)| at)
			.collect();
		let first = *crouches
			.first()
			.unwrap_or_else(|| panic!("{vessel:?} never braced on the wall"));
		let last = *crouches.last().expect("at least one crouch");
		assert!(
			!drawn[last + 1..].iter().any(|frame| {
				frame.pose.wall.is_some()
					&& frame
						.pose
						.locomotion
						.is_some_and(|locomotion| locomotion.state == HuskMotionState::Crouch)
			}),
			"{vessel:?}: a wall Crouch after the last one"
		);
		let wall = drawn[last].pose.wall.expect("the last brace has a wall");
		let (planted, other) = planted_sole(&drawn[last].soles, &drawn[last].pose, wall);
		let first_sole = drawn[first]
			.soles
			.iter()
			.find(|sole| sole.part == planted.part)
			.expect("the planted foot is on the model");
		let first_distance = first_sole.distance(wall.point);
		for &at in &crouches {
			let frame = &drawn[at];
			let sole = frame
				.soles
				.iter()
				.find(|sole| sole.part == planted.part)
				.unwrap_or_else(|| panic!("{vessel:?}: the planted foot leaves the model"));
			assert!(
				sole.targeted,
				"{vessel:?}: a wall Crouch has no target for the planted limb"
			);
			assert!(
				sole.distance(wall.point) <= first_distance + 0.1,
				"{vessel:?}: the sole wanders away from the contact at {:?}",
				sole.at
			);
			assert!(
				sole.distance(wall.point) + 1e-3 >= planted.distance(wall.point),
				"{vessel:?}: the brace was closer to the contact before its last frame"
			);
		}
		// The brace names the planted limb, and keeps naming it as the body
		// rises: a transform routed to another part never lands on this
		// sole, however its numbers are arranged.
		assert!(
			drawn[last].sent.contains(&planted.part)
				|| crouches
					.iter()
					.skip(crouches.len() / 2)
					.any(|at| drawn[*at].sent.contains(&planted.part)),
			"{vessel:?}: the late brace never sent the planted limb"
		);
		assert!(
			planted.distance(wall.point) + 0.05 < first_distance,
			"{vessel:?}: the sole does not travel to the face: {first_distance} then {}",
			planted.distance(wall.point)
		);

		// The final brace: the model's own sole is on the face, at the
		// contact's height, on the body's patch of the wall.
		let gap = (planted.at - wall.point).dot(wall.normal);
		let height = planted.at.y - wall.point.y;
		let lateral = (planted.at - wall.point - wall.normal * gap).length();
		let half_width = drawn[last].pose.half_width();
		eprintln!(
			"{vessel:?}: the drawn sole is {gap:.3} m off the face, {height:+.3} m from the \
			 contact's height, {lateral:.3} m to the side (the body's half width is {half_width:.3} m)"
		);
		assert!(
			(-0.002..=0.04).contains(&gap),
			"{vessel:?}: the sole stands {gap} m off the face"
		);
		assert!(
			height.abs() <= 0.04,
			"{vessel:?}: the sole is {height} m from the contact's height"
		);
		assert!(
			lateral <= half_width,
			"{vessel:?}: the sole is {lateral} m to the side of the contact"
		);
		assert!(
			other.distance(wall.point) > planted.distance(wall.point) + 0.005,
			"{vessel:?}: the other fore sole is as close to the contact as the planted one"
		);

		// The rig eased the limb toward that target rather than putting it
		// there: the proof composes the target, and the host owns the way.
		let eased: Vec<f32> = crouches.iter().filter_map(|&at| drawn[at].eased).collect();
		assert!(
			!eased.is_empty(),
			"{vessel:?}: the brace sent no fore limb offset"
		);
		assert!(
			eased
				.iter()
				.all(|seconds| *seconds > 0.0 && *seconds <= 0.1),
			"{vessel:?}: a brace eased over {eased:?} s"
		);

		// The push-off lets the wall go, and the leap and the recovery come
		// in their stages, in order, with no face.
		let after = |state| {
			drawn
				.iter()
				.enumerate()
				.skip(last + 1)
				.find(|(_, frame)| {
					frame
						.pose
						.locomotion
						.is_some_and(|locomotion| locomotion.state == state)
				})
				.map(|(at, _)| at)
		};
		let air =
			after(HuskMotionState::Air).unwrap_or_else(|| panic!("{vessel:?} never pushed off"));
		let land =
			after(HuskMotionState::Land).unwrap_or_else(|| panic!("{vessel:?} never landed"));
		let recover =
			after(HuskMotionState::Recover).unwrap_or_else(|| panic!("{vessel:?} never recovered"));
		assert!(
			air < land && land < recover,
			"{vessel:?}: air {air}, land {land}, recover {recover}"
		);
		for (name, at) in [("air", air), ("land", land), ("recover", recover)] {
			assert!(
				drawn[at].pose.wall.is_none(),
				"{vessel:?}: a wall held through the {name}"
			);
		}

		// The same hunt at a nonzero scene origin composes the same sole in
		// the hunt's frame: the root carries the origin, and the proof takes
		// it back out.
		let shifted = draw(vessel, &poses, OFF_ORIGIN);
		for (zero, moved) in drawn.iter().zip(&shifted) {
			assert_eq!(zero.soles.len(), moved.soles.len());
			for (one, other) in zero.soles.iter().zip(&moved.soles) {
				assert_eq!(one.part, other.part);
				let drift = (one.at - other.at).length();
				assert!(
					drift < 1e-5,
					"{vessel:?}: the scene origin moves the sole {drift} m at {:?}",
					zero.pose.position
				);
			}
		}
	}

	// A bird flies: a face drawn under it is not a foot, and changes
	// nothing about how it carries itself.
	{
		let pose = HuskPose {
			wall: Some(WallContact {
				point: Vec3::new(0.0, FLOOR + 0.2, 2.0),
				normal: Vec3::new(0.0, 0.0, -1.0),
				height: 0.2,
			}),
			locomotion: Some(reapers_rules::HuskLocomotion {
				state: HuskMotionState::Crouch,
				state_fraction: 0.9,
				support_height: FLOOR,
				next_foothold: None,
			}),
			..HuskPose::new(Vessel::Bird, Vec3::new(0.0, -0.2, 1.9), 0.0)
		};
		let drawn = draw(Vessel::Bird, &[pose; 8], [0.0; 3]);
		assert!(
			drawn.iter().all(|frame| frame.soles.is_empty()),
			"a bird grew a fore foot"
		);
	}

	// A frozen husk given a pose with no wall holds the pose the ice
	// caught, but asks for no new reach: the helper that used to answer
	// from the gait's last wall is gone, and nothing at the rig may claim
	// the frozen body is still braced.
	{
		let scene = Scene::new(SceneId(0x4A13));
		let mut rig = HuskRig::spawn(&scene, Vessel::Ape, &edition(Vessel::Ape));
		let posed = play(Vessel::Ape);
		let braced = posed
			.iter()
			.rev()
			.find(|pose| {
				pose.wall.is_some()
					&& pose
						.locomotion
						.is_some_and(|locomotion| locomotion.state == HuskMotionState::Crouch)
			})
			.expect("an ape braces on the wall");
		rig.place(braced);
		rig.animate(
			&scene,
			1.0 / 60.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		let _ = scene.take_ops();
		let open = HuskPose {
			wall: None,
			..*braced
		};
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
		rig.place(&open);
		rig.animate(&scene, 1.0 / 60.0, frozen.0, frozen.1);
		let pinned = scene.take_ops();
		assert!(open.wall.is_none());
		assert!(
			pinned
				.iter()
				.all(|op| !matches!(op, Op::SetPartOffset { seconds, .. } if *seconds > 0.0)),
			"a frozen no-wall pose eased toward a reach"
		);
		rig.place(&open);
		rig.animate(&scene, 1.0 / 60.0, frozen.0, frozen.1);
		assert!(
			!scene
				.take_ops()
				.iter()
				.any(|op| matches!(op, Op::SetPartOffset { .. })),
			"a held frozen pose sent another part offset"
		);
	}

	// Without a room there is no face to plant on, and the husk moves as it
	// always has.
	for vessel in WALKERS {
		let frames = open_frames(vessel);
		let drawn = draw(vessel, &frames, [0.0; 3]);
		assert!(
			drawn.iter().all(|frame| frame.pose.wall.is_none()),
			"{vessel:?}: a wall without a room"
		);
	}

	// An ordinary leap across the floor never reaches a wall either.
	for vessel in WALKERS {
		let frames = leap(vessel, 3.8, 0.0);
		let drawn = draw(vessel, &frames, [0.0; 3]);
		assert!(
			drawn.iter().all(|frame| frame.pose.wall.is_none()),
			"{vessel:?}: a wall through a floor leap"
		);
	}
}

// The proof sheet ---------------------------------------------------------

/// One camera's place in the scene's own axes.
#[derive(Clone, Copy)]
struct Eye {
	at: [f32; 3],
	look: [f32; 3],
}

/// A one-metre quad facing +z, as a GLB, for the proof's wall card and
/// contact bead: a faint surface to see the foot against.
fn quad_glb() -> Vec<u8> {
	use serde_json::json;
	let positions: [[f32; 3]; 4] = [
		[-0.5, -0.5, 0.0],
		[0.5, -0.5, 0.0],
		[0.5, 0.5, 0.0],
		[-0.5, 0.5, 0.0],
	];
	let normals: [[f32; 3]; 4] = [[0.0, 0.0, 1.0]; 4];
	let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
	let mut bin = Vec::new();
	let mut views = Vec::new();
	let mut push = |bytes: &[u8], target: u32| {
		while bin.len() % 4 != 0 {
			bin.push(0);
		}
		views.push(json!({
			"buffer": 0,
			"byteOffset": bin.len(),
			"byteLength": bytes.len(),
			"target": target,
		}));
		bin.extend_from_slice(bytes);
		views.len() - 1
	};
	let position_view = push(
		&positions
			.iter()
			.flatten()
			.flat_map(|value| (*value).to_le_bytes())
			.collect::<Vec<u8>>(),
		34962,
	);
	let normal_view = push(
		&normals
			.iter()
			.flatten()
			.flat_map(|value| (*value).to_le_bytes())
			.collect::<Vec<u8>>(),
		34962,
	);
	let index_view = push(
		&indices
			.iter()
			.flat_map(|value| (*value).to_le_bytes())
			.collect::<Vec<u8>>(),
		34963,
	);
	while bin.len() % 4 != 0 {
		bin.push(0);
	}
	let gltf = json!({
		"asset": { "version": "2.0", "generator": "reapers wall plant proof" },
		"scene": 0,
		"scenes": [{ "nodes": [0] }],
		"nodes": [{ "mesh": 0 }],
		"meshes": [{
			"primitives": [{
				"attributes": { "POSITION": 0, "NORMAL": 1 },
				"indices": 2,
				"material": 0,
			}],
		}],
		"materials": [{
			"pbrMetallicRoughness": {
				"baseColorFactor": [0.8, 0.8, 0.82, 1.0],
				"metallicFactor": 0.0,
				"roughnessFactor": 0.95,
			},
			"doubleSided": true,
		}],
		"buffers": [{ "byteLength": bin.len() }],
		"bufferViews": views,
		"accessors": [
			{ "bufferView": position_view, "componentType": 5126, "count": 4, "type": "VEC3" },
			{ "bufferView": normal_view, "componentType": 5126, "count": 4, "type": "VEC3" },
			{ "bufferView": index_view, "componentType": 5123, "count": 6, "type": "SCALAR" },
		],
	});
	let mut text = serde_json::to_vec(&gltf).unwrap();
	while text.len() % 4 != 0 {
		text.push(b' ');
	}
	let total = 12 + 8 + text.len() + 8 + bin.len();
	let mut glb = Vec::with_capacity(total);
	glb.extend_from_slice(b"glTF");
	glb.extend_from_slice(&2_u32.to_le_bytes());
	glb.extend_from_slice(&u32::try_from(total).unwrap().to_le_bytes());
	glb.extend_from_slice(&u32::try_from(text.len()).unwrap().to_le_bytes());
	glb.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes());
	glb.extend_from_slice(&text);
	glb.extend_from_slice(&u32::try_from(bin.len()).unwrap().to_le_bytes());
	glb.extend_from_slice(&0x004E_4942_u32.to_le_bytes());
	glb.extend_from_slice(&bin);
	glb
}

/// The scene's place of a point in the hunt's frame.
fn scene(at: Vec3) -> [f32; 3] {
	[at.x as f32, at.y as f32, -at.z as f32]
}

fn hunt_eye(at: Vec3) -> Eye {
	Eye {
		at: [0.0; 3],
		look: scene(at),
	}
}

/// A camera off the side the foot is planted on, `towards` being that way
/// across the floor and `ahead` the way the body faces: far enough round to
/// see the face the foot is on, not flat against it.
fn side_eye(at: Vec3, towards: Vec3, ahead: Vec3) -> Eye {
	Eye {
		at: [
			(at.x + towards.x * 1.7 + ahead.x * 0.8) as f32,
			(at.y + 0.1) as f32,
			-(at.z + towards.z * 1.7 + ahead.z * 0.8) as f32,
		],
		look: scene(at),
	}
}

fn wall_eye(athwart: Vec3, face: Vec3, towards: Vec3) -> Eye {
	Eye {
		at: [
			(face.x + towards.x * 0.9) as f32,
			(face.y + 0.35) as f32,
			-face.z as f32 - 0.9,
		],
		look: scene(athwart),
	}
}

/// The path the proof's own wall card is loaded from; the bytes are built
/// here, not read from the app's assets.
const WALL_CARD: &str = "proof/wall_card.glb";

/// A renderer and a scene to draw one sheet through.
struct Painter {
	renderer: Renderer,
	scene: Scene,
	size: (u32, u32),
	card: Option<NodeId>,
	bead: Option<NodeId>,
}

impl Painter {
	fn new(gpu: &leptoskit_3d::Gpu, id: u32, size: (u32, u32)) -> Self {
		let renderer = Renderer::new(gpu);
		let scene = Scene::new(SceneId(id));
		light_hunt(&scene, false);
		scene.push(leptoskit_3d::Op::SetBackdrop(
			leptoskit_3d::Backdrop::Color([0.16, 0.16, 0.17, 1.0]),
		));
		let mut painter = Self {
			renderer,
			scene,
			size,
			card: None,
			bead: None,
		};
		painter.apply();
		painter
	}

	/// Draws the measured face as a faint card and the contact as a bead,
	/// so the eye can see the wall the foot is on. The card is the proof's
	/// own quad, built by [`quad_glb`]; the bead faces the camera.
	fn civilise(&mut self, face: Vec3) {
		let asset: AssetId = self.scene.load(WALL_CARD);
		let card = self.scene.spawn_in(Some(asset), None);
		self.scene.push(leptoskit_3d::Op::SetTransform {
			node: card,
			transform: Transform {
				translation: [face.x as f32, (face.y + 0.3) as f32, -face.z as f32],
				rotation: [0.0, 0.0, 0.0, 1.0],
				scale: [2.6, 1.9, 1.0],
			},
		});
		self.scene.set_material(
			card,
			None,
			leptoskit_3d::MaterialOverride {
				color: Some([0.72, 0.72, 0.74, 0.45]),
				opacity: Some(0.45),
				..leptoskit_3d::MaterialOverride::default()
			},
		);
		let bead = self.scene.spawn_in(Some(asset), None);
		self.scene.set_material(
			bead,
			None,
			leptoskit_3d::MaterialOverride {
				color: Some([1.0, 0.42, 0.12, 1.0]),
				opacity: Some(1.0),
				..leptoskit_3d::MaterialOverride::default()
			},
		);
		self.card = Some(card);
		self.bead = Some(bead);
	}

	/// Puts the bead on the contact, turned to face `eye`.
	fn mark(&mut self, face: Vec3, eye: Eye) {
		let Some(bead) = self.bead else {
			return;
		};
		let at = [face.x as f32, face.y as f32, -face.z as f32 + 0.01];
		let angle = (eye.at[0] - at[0]).atan2(eye.at[2] - at[2]);
		let turn = [0.0, angle.sin(), 0.0, angle.cos()];
		self.scene.push(leptoskit_3d::Op::SetTransform {
			node: bead,
			transform: Transform {
				translation: at,
				rotation: turn,
				scale: [0.07, 0.07, 1.0],
			},
		});
	}

	fn apply(&mut self) {
		let world = self.renderer.world_mut();
		world.apply(self.scene.take_ops());
		for (asset, path) in world.take_loads() {
			let bytes = if path == WALL_CARD {
				quad_glb()
			} else {
				let file = format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"));
				std::fs::read(&file).unwrap_or_else(|error| panic!("{file}: {error}"))
			};
			world.asset_loaded(asset, Ok(Arc::new(Asset::from_slice(&bytes).unwrap())));
		}
	}

	fn step(&mut self) {
		self.apply();
		self.renderer.advance(1.0 / 60.0);
	}

	fn shot(&mut self, eye: Eye) -> Vec<u8> {
		self.scene.push(leptoskit_3d::Op::SetCamera {
			transform: look_at(eye.at, eye.look, [0.0, 1.0, 0.0]),
			fov_y: HUNT_FOV as f32,
			near: 0.05,
			far: 50.0,
		});
		self.apply();
		self.renderer
			.render_to_rgba(self.size.0, self.size.1)
			.unwrap()
	}
}

fn save(dir: &std::path::Path, name: &str, pixels: &[u8], (width, height): (u32, u32)) {
	let path = dir.join(format!("{name}.png"));
	let file = std::fs::File::create(&path).unwrap();
	let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
	encoder.set_color(png::ColorType::Rgba);
	encoder.set_depth(png::BitDepth::Eight);
	encoder
		.write_header()
		.unwrap()
		.write_image_data(pixels)
		.unwrap();
	eprintln!("wrote {}", path.display());
}

/// The six stages of a wall encounter a proof sheet must show, in order.
const STAGES: [&str; 6] = ["run", "brace_early", "brace_late", "air", "land", "recover"];

/// Where each stage of an encounter is in `drawn`, as an index, or `None`
/// when the hunt never reached it.
fn stages(drawn: &[Drawn]) -> [(&'static str, Option<usize>); 6] {
	let is = |frame: &Drawn, state| {
		frame
			.pose
			.locomotion
			.is_some_and(|locomotion| locomotion.state == state)
	};
	let walled =
		|frame: &Drawn, state: HuskMotionState| frame.pose.wall.is_some() && is(frame, state);
	let run = drawn
		.iter()
		.position(|frame| walled(frame, HuskMotionState::Run));
	let early = drawn.iter().position(|frame| {
		walled(frame, HuskMotionState::Crouch)
			&& frame.pose.locomotion.unwrap().state_fraction > 0.4
	});
	let late = drawn
		.iter()
		.rposition(|frame| walled(frame, HuskMotionState::Crouch));
	let air = late.and_then(|at| {
		drawn[at..]
			.iter()
			.position(|frame| is(frame, HuskMotionState::Air))
			.map(|offset| at + offset)
	});
	let land = air.and_then(|at| {
		drawn[at..]
			.iter()
			.position(|frame| is(frame, HuskMotionState::Land))
			.map(|offset| at + offset)
	});
	let recover = land.and_then(|at| {
		drawn[at..]
			.iter()
			.position(|frame| is(frame, HuskMotionState::Recover))
			.map(|offset| at + offset)
	});
	[
		(STAGES[0], run),
		(STAGES[1], early),
		(STAGES[2], late),
		(STAGES[3], air),
		(STAGES[4], land),
		(STAGES[5], recover),
	]
}

/// The six stages of `vessel`'s encounter, in order, or a panic naming the
/// walker and every stage the hunt never reached. Called before a sheet is
/// drawn or a file is written for the walker.
fn require_stages(vessel: Vessel, drawn: &[Drawn]) -> [(&'static str, usize); 6] {
	let found = stages(drawn);
	let missing: Vec<&str> = found
		.iter()
		.filter(|(_, at)| at.is_none())
		.map(|(name, _)| *name)
		.collect();
	assert!(
		missing.is_empty(),
		"{vessel:?}: the wall sheet is missing stage {missing:?}"
	);
	let stages: Vec<(&'static str, usize)> = found
		.iter()
		.map(|(name, at)| (*name, at.expect("every stage is present")))
		.collect();
	let ordered = stages.windows(2).all(|pair| pair[0].1 < pair[1].1);
	assert!(
		ordered,
		"{vessel:?}: the wall stages are out of order: {stages:?}"
	);
	for (name, at) in &stages[3..] {
		assert!(
			drawn[*at].pose.wall.is_none(),
			"{vessel:?}: the {name} stage holds a wall"
		);
	}
	stages.try_into().expect("six stages")
}

fn leap_stages() -> [(&'static str, usize); 3] {
	// Gather, mid-flight, and the deepest landing.
	[("crouch", 6), ("air", 26), ("land", 54)]
}

/// The real renderer's proof sheet: every walker's wall plant beside its
/// ordinary floor leap, from the hunt's eye and from the side and the
/// wall. Written outside the repository; ignored so a normal test run does
/// not need a GPU.
#[test]
#[ignore = "writes the renderer proof sheet; run with --ignored"]
#[allow(
	clippy::too_many_lines,
	reason = "one sheet: every walker's plant, its leap and its angles"
)]
fn wall_plant_proof_sheet() {
	let Some(gpu) = (match leptoskit_3d::Gpu::headless() {
		Ok(gpu) => Some(gpu),
		Err(error) if error.is_unavailable() => {
			eprintln!("skipping the proof sheet: {error}");
			None
		}
		Err(error) => panic!("{error}"),
	}) else {
		return;
	};
	let dir = std::env::var("REAPERS_WALL_PROOF").map_or_else(
		|_| std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("wall"),
		std::path::PathBuf::from,
	);
	std::fs::create_dir_all(&dir).unwrap();
	let size = (420, 640);
	for (index, vessel) in WALKERS.into_iter().enumerate() {
		let frames = play(vessel);
		let drawn = draw(vessel, &frames, [0.0; 3]);
		// Every stage is named before anything is drawn or written: a
		// missing one names the walker and the stage, not a shorter sheet.
		let stages = require_stages(vessel, &drawn);
		let planted = planted_part(&drawn);
		let mut painter = Painter::new(&gpu, 0x4A20 + index as u32, size);
		let nft = edition(vessel);
		let mut rig = HuskRig::spawn(&painter.scene, vessel, &nft);
		if let Some(face) = drawn
			.iter()
			.find_map(|frame| frame.pose.wall.map(|wall| wall.point))
		{
			painter.civilise(face);
		}
		let mut next = 0;
		let mut reached = 0;
		for (at, frame) in drawn.iter().enumerate() {
			let pose = frame.pose;
			rig.place(&pose);
			rig.animate(
				&painter.scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			painter.step();
			if next < stages.len() && stages[next].1 == at {
				let (name, _) = stages[next];
				let eye = hunt_eye(pose.position);
				if let Some(wall) = pose.wall {
					painter.mark(wall.point, eye);
				}
				let pixels = painter.shot(eye);
				save(&dir, &format!("{}_{}", vessel.name(), name), &pixels, size);
				if let Some(wall) = pose.wall {
					let plant = pose.position;
					// The foot is on one side of the body, so the side
					// camera goes that way. The sole is the one the frame's
					// own transforms put on the wall, not the gait's answer.
					let toe = frame
						.soles
						.iter()
						.find(|sole| sole.part == planted)
						.expect("the planted foot is on the model");
					let towards = if (toe.at - plant).dot(pose.left()) >= 0.0 {
						pose.left()
					} else {
						-pose.left()
					};
					let side = side_eye(plant, towards, pose.forward());
					painter.mark(wall.point, side);
					let pixels = painter.shot(side);
					save(
						&dir,
						&format!("{}_{}_side", vessel.name(), name),
						&pixels,
						size,
					);
					if name == "brace_late" {
						let wall_eye = wall_eye(plant, wall.point, towards);
						painter.mark(wall.point, wall_eye);
						if let Some(card) = painter.card {
							painter.scene.set_visible(card, false);
						}
						let pixels = painter.shot(wall_eye);
						if let Some(card) = painter.card {
							painter.scene.set_visible(card, true);
						}
						save(
							&dir,
							&format!("{}_{}_wall", vessel.name(), name),
							&pixels,
							size,
						);
					}
				}
				next += 1;
				reached += 1;
			}
			if next == stages.len() {
				break;
			}
		}
		assert_eq!(reached, stages.len(), "{vessel:?}: a stage was not drawn");

		// The same walker's ordinary leap, so the plant has something to be
		// compared with.
		let leap = leap(vessel, 3.8, 0.0);
		let mut painter = Painter::new(&gpu, 0x4A30 + index as u32, size);
		let mut rig = HuskRig::spawn(&painter.scene, vessel, &nft);
		let leap_stages = leap_stages();
		let mut next = 0;
		for (at, pose) in leap.iter().enumerate() {
			rig.place(pose);
			rig.animate(
				&painter.scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			painter.step();
			if next < leap_stages.len() && leap_stages[next].1 == at {
				let (name, _) = leap_stages[next];
				let pixels = painter.shot(hunt_eye(pose.position));
				save(
					&dir,
					&format!("{}_leap_{}", vessel.name(), name),
					&pixels,
					size,
				);
				next += 1;
			}
		}
		assert_eq!(
			next,
			leap_stages.len(),
			"{vessel:?}: a leap stage was not drawn"
		);
	}
}
