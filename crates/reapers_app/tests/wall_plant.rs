//! The wall plant in a real hunt: the rules' measured face, through the
//! game's own sim and rig, held against the foot the renderer draws, and a
//! proof sheet of what it looks like.
//!
//! The measurement needs no GPU and runs with the rest of the suite: a
//! seeded hunt in a drawn room whose husk bolts at the far wall, replayed
//! through [`HuskRig`] a frame at a time, with the front of the planted
//! sole held against [`HuskPose::wall`]. The sheet draws the same frames
//! through `leptoskit_3d`, from the hunt's eye, the side and the wall, and
//! puts an ordinary floor leap beside them:
//!
//! ```sh
//! REAPERS_WALL_PROOF=/tmp/reapers-wall cargo test -p reapers_app \
//!   --test wall_plant -- --ignored --nocapture
//! ```
//!
//! It is ignored because a normal test run should not need a GPU.

#![cfg(not(target_arch = "wasm32"))]
#![recursion_limit = "256"]

use std::sync::Arc;

use leptoskit_3d::Asset;
use leptoskit_3d::AssetId;
use leptoskit_3d::NodeId;
use leptoskit_3d::Renderer;
use leptoskit_3d::SceneId;
use leptoskit_3d::Transform;
use leptoskit_3d::client::Scene;
use reapers_app::hunt::arena::HUNT_FOV;
use reapers_app::render::camera::look_at;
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
use reapers_rules::Weapon;
use reapers_rules::market_listings;

/// The walkers a measured wall is planted on.
const WALKERS: [Vessel; 4] = [Vessel::Ape, Vessel::Penguin, Vessel::Llama, Vessel::Robot];

/// The seed of every hunt here: the first that bolts at the wall for all
/// four walkers.
const SEED: i64 = 0;

/// The hunt's floor, below the eye.
const FLOOR: f64 = -1.45;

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

/// What one drawn frame of a hunt came to, for the proof.
#[derive(Clone, Copy)]
struct Drawn {
	pose: HuskPose,
	/// The front of the planted sole, in the hunt's own frame.
	toe: Option<Vec3>,
}

/// Replays `frames` through a husk's rig, a sixtieth of a second a frame,
/// and keeps where the near foot was drawn on each braced frame.
fn draw_rig(vessel: Vessel, frames: &[HuskPose]) -> Vec<Drawn> {
	let scene = Scene::new(SceneId(0x4A11));
	let mut rig = HuskRig::spawn(&scene, vessel, &edition(vessel));
	let mut drawn = Vec::with_capacity(frames.len());
	for pose in frames {
		rig.place(pose);
		rig.animate(
			&scene,
			1.0 / 60.0,
			HuskMood::default(),
			HuskPlight::default(),
		);
		drawn.push(Drawn {
			pose: *pose,
			toe: rig.planted_toe(),
		});
		let _ = scene.take_ops();
	}
	drawn
}

/// The frames of a brace, with the foot the renderer drew on each.
fn brace_frames(drawn: &[Drawn]) -> impl Iterator<Item = (f64, HuskPose, Vec3)> + '_ {
	drawn.iter().filter_map(|frame| {
		let locomotion = frame.pose.locomotion?;
		let toe = frame.toe?;
		(locomotion.state == HuskMotionState::Crouch).then_some((
			locomotion.state_fraction,
			frame.pose,
			toe,
		))
	})
}

/// The last frame of the brace: the tick before the push-off.
fn last_brace(drawn: &[Drawn]) -> Option<(HuskPose, Vec3)> {
	drawn
		.iter()
		.filter_map(|frame| {
			let locomotion = frame.pose.locomotion?;
			let toe = frame.toe?;
			(locomotion.state == HuskMotionState::Crouch).then_some((frame.pose, toe))
		})
		.next_back()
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
	reason = "one encounter, held against the face for every walker"
)]
fn a_real_hunt_plants_a_foot_on_the_measured_wall() {
	for vessel in WALKERS {
		let frames = play(vessel);
		let drawn = draw_rig(vessel, &frames);
		let walled: Vec<&Drawn> = drawn
			.iter()
			.filter(|frame| frame.pose.wall.is_some())
			.collect();
		assert!(!walled.is_empty(), "{vessel:?} never found the wall");

		// A plant exists only while the body runs at the face or braces on
		// it, and every brace frame has a foot reaching it.
		for frame in &drawn {
			let state = frame.pose.locomotion.map(|locomotion| locomotion.state);
			if frame.pose.wall.is_some() {
				assert!(
					matches!(state, Some(HuskMotionState::Run | HuskMotionState::Crouch)),
					"{vessel:?}: a plant in {state:?}"
				);
			} else {
				assert!(
					frame.toe.is_none(),
					"{vessel:?}: a foot on a wall that is gone at {:?}",
					frame.pose.position
				);
			}
		}

		let (planted, toe) =
			last_brace(&drawn).unwrap_or_else(|| panic!("{vessel:?} never braced on the wall"));
		let wall = planted.wall.expect("the last brace has a wall");
		let gap = (toe - wall.point).dot(wall.normal);
		let height = toe.y - wall.point.y;
		let lateral = (toe - wall.point - wall.normal * gap).length();
		let half_width = planted.half_width();
		eprintln!(
			"{vessel:?}: the drawn sole is {gap:.3} m off the face, {height:+.3} m from the \
			 contact's height, {lateral:.3} m to the side (the body's half width is {half_width:.3} m)"
		);

		// The drawn sole is out from the measured face, not inside it, and
		// on the body's own patch of the wall at the plant's height.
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

		// The foot comes to the face over the brace rather than already
		// being there: the first reaching frame is farther away than the
		// last.
		let mut reaches = brace_frames(&drawn).filter(|(fraction, ..)| *fraction <= 0.5);
		let (_, first, first_toe) = reaches
			.next()
			.unwrap_or_else(|| panic!("{vessel:?} never reached for the wall"));
		let first_wall = first.wall.unwrap();
		let first_gap = (first_toe - first_wall.point).length();
		let last_gap = (toe - wall.point).length();
		assert!(
			last_gap + 0.05 < first_gap,
			"{vessel:?}: the foot does not travel to the face: {first_gap} then {last_gap}"
		);

		// The push-off lets the wall go, and the leap and the recovery draw
		// no foot on a face.
		let after = drawn
			.iter()
			.position(|frame| {
				frame
					.pose
					.locomotion
					.is_some_and(|locomotion| locomotion.state == HuskMotionState::Air)
			})
			.unwrap_or_else(|| panic!("{vessel:?} never pushed off"));
		for frame in &drawn[after..] {
			assert!(
				frame.toe.is_none(),
				"{vessel:?}: a foot on the wall in the air"
			);
		}
	}

	// A bird flies: a face drawn under it is not a foot, and changes
	// nothing about how it carries itself.
	{
		let scene = Scene::new(SceneId(0x4A12));
		let mut rig = HuskRig::spawn(&scene, Vessel::Bird, &edition(Vessel::Bird));
		let pose = HuskPose {
			wall: Some(reapers_rules::WallContact {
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
		for _ in 0..8 {
			rig.place(&pose);
			rig.animate(
				&scene,
				1.0 / 60.0,
				HuskMood::default(),
				HuskPlight::default(),
			);
			assert!(rig.planted_toe().is_none());
			let _ = scene.take_ops();
		}
	}

	// Without a room there is no face to plant on, and the husk moves as it
	// always has.
	for vessel in WALKERS {
		let frames = open_frames(vessel);
		let drawn = draw_rig(vessel, &frames);
		assert!(drawn.iter().all(|frame| frame.toe.is_none()));
		assert!(drawn.iter().all(|frame| frame.pose.wall.is_none()));
	}

	// An ordinary leap across the floor never reaches a wall either.
	for vessel in WALKERS {
		let frames = leap(vessel, 3.8, 0.0);
		let drawn = draw_rig(vessel, &frames);
		assert!(drawn.iter().all(|frame| frame.toe.is_none()));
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

/// Where each stage of an encounter is in `frames`, as an index.
fn stages(frames: &[HuskPose]) -> Vec<(&'static str, usize)> {
	let walled = |pose: &HuskPose, state| {
		pose.wall.is_some() && pose.locomotion.is_some_and(|l| l.state == state)
	};
	let run = frames
		.iter()
		.position(|pose| walled(pose, HuskMotionState::Run));
	let early = frames.iter().position(|pose| {
		walled(pose, HuskMotionState::Crouch) && pose.locomotion.unwrap().state_fraction > 0.4
	});
	let last = frames
		.iter()
		.rposition(|pose| walled(pose, HuskMotionState::Crouch));
	let air = last.and_then(|at| {
		frames[at..]
			.iter()
			.position(|pose| {
				pose.locomotion
					.is_some_and(|l| l.state == HuskMotionState::Air)
			})
			.map(|offset| at + offset)
	});
	let land = air.and_then(|at| {
		frames[at..]
			.iter()
			.position(|pose| {
				pose.locomotion
					.is_some_and(|l| l.state == HuskMotionState::Land)
			})
			.map(|offset| at + offset)
	});
	let recover = land.and_then(|at| {
		frames[at..]
			.iter()
			.position(|pose| {
				pose.locomotion
					.is_some_and(|l| l.state == HuskMotionState::Recover)
			})
			.map(|offset| at + offset)
	});
	[
		("run", run),
		("brace_early", early),
		("brace_late", last),
		("air", air),
		("land", land),
		("recover", recover),
	]
	.into_iter()
	.filter_map(|(name, at)| at.map(|at| (name, at)))
	.collect()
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
		let stages = stages(&frames);
		let mut painter = Painter::new(&gpu, 0x4A20 + index as u32, size);
		let nft = edition(vessel);
		let mut rig = HuskRig::spawn(&painter.scene, vessel, &nft);
		if let Some(face) = frames
			.iter()
			.find_map(|pose| pose.wall.map(|wall| wall.point))
		{
			painter.civilise(face);
		}
		let mut next = 0;
		let mut reached = 0;
		for (at, pose) in frames.iter().enumerate() {
			rig.place(pose);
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
					// camera goes that way.
					let toe = rig.planted_toe().unwrap_or(plant);
					let towards = if (toe - plant).dot(pose.left()) >= 0.0 {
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
