//! The renderer's proof sheets for how each husk carries itself in the hunt.
//!
//! This draws real frames through `leptoskit_3d`, from the hunt's own framing
//! (`light_hunt`) and camera, into a directory outside the repository. The
//! same phases are drawn before and after a change to the rig, so the files
//! can be laid side by side as a contact sheet:
//!
//! ```sh
//! REAPERS_MOTION_PROOF=/tmp/reapers-motion/before cargo test -p reapers_app \
//!   --test creature_motion_proof -- --ignored --nocapture
//! ```
//!
//! It is ignored because a normal test run should not need a GPU; the pose
//! is covered by the GPU-free unit tests in `render::gait` and `render::husk`.

#![cfg(not(target_arch = "wasm32"))]
#![recursion_limit = "256"]

use std::f64::consts::PI;
use std::sync::Arc;

use leptoskit_3d::Asset;
use leptoskit_3d::Renderer;
use leptoskit_3d::client::Scene;
use reapers_app::hunt::arena::HUNT_FOV;
use reapers_app::render::camera::look_at;
use reapers_app::render::husk::HuskMood;
use reapers_app::render::husk::HuskRig;
use reapers_app::render::reaction::HuskPlight;
use reapers_app::render::scene::light_hunt;
use reapers_rules::HuskLocomotion;
use reapers_rules::HuskMotionState;
use reapers_rules::HuskPose;
use reapers_rules::Nft;
use reapers_rules::NftCollection;
use reapers_rules::Vec3;
use reapers_rules::Vessel;
use reapers_rules::market_listings;

/// One edition of every collection, so all five edition families are seen.
fn editions() -> Vec<(NftCollection, Nft)> {
	NftCollection::ALL
		.into_iter()
		.map(|collection| {
			let nft = market_listings()
				.into_iter()
				.find(|nft| nft.collection == collection)
				.unwrap();
			(collection, nft)
		})
		.collect()
}

/// The middle of a grounded husk standing on the hunt's floor, from the eye.
fn standing(vessel: Vessel) -> f64 {
	-1.45 + vessel.half_height()
}

/// A walked pose of `vessel` at `angle` on a circle of `radius` metres around
/// the player, facing the way it travels.
fn orbiting(vessel: Vessel, radius: f64, angle: f64) -> HuskPose {
	let (sin, cos) = angle.sin_cos();
	let heading = PI / 2.0 + angle;
	HuskPose {
		ground: Some(-1.45),
		locomotion: Some(HuskLocomotion {
			state: HuskMotionState::Walk,
			state_fraction: 0.0,
			support_height: -1.45,
			next_foothold: None,
		}),
		..HuskPose::new(
			vessel,
			Vec3::new(radius * sin, standing(vessel), radius * cos),
			heading,
		)
	}
}

/// One drawn frame: a pose, the pace the rules say it moves at, and what the
/// fight is doing to it.
struct Frame {
	pose: HuskPose,
	mood: HuskMood,
	plight: HuskPlight,
}

/// A walk of `vessel` at `radius` metres, at sixty steps a second, for
/// `frames` frames.
fn walk_frames(vessel: Vessel, radius: f64, frames: usize) -> Vec<Frame> {
	let mood = HuskMood {
		speed: vessel.walk_speed(),
		..HuskMood::default()
	};
	let mut angle = -0.9;
	(0..frames)
		.map(|_| {
			angle += mood.speed / radius / 60.0;
			Frame {
				pose: orbiting(vessel, radius, angle),
				mood,
				plight: HuskPlight::default(),
			}
		})
		.collect()
}

/// A leap of `vessel` from the hunt's floor: gather, flight along a real arc,
/// landing and recovery, at sixty frames a second.
fn leap_frames(vessel: Vessel, radius: f64) -> Vec<Frame> {
	let floor = -1.45;
	let centre = floor + vessel.half_height();
	let mood = HuskMood {
		speed: vessel.walk_speed(),
		..HuskMood::default()
	};
	let mut frames = Vec::new();
	let mut add = |state, fraction, height, leaping| {
		frames.push(Frame {
			pose: HuskPose {
				leaping,
				ground: Some(floor),
				locomotion: Some(HuskLocomotion {
					state,
					state_fraction: fraction,
					support_height: floor,
					next_foothold: None,
				}),
				..HuskPose::new(vessel, Vec3::new(0.0, height, radius), PI - 0.65)
			},
			mood,
			plight: HuskPlight::default(),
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

/// Replays `frames` and draws the one at `capture`, at the hunt's camera,
/// through the host's own world so the rig's eases play out as they do in
/// the game.
fn capture(
	gpu: &leptoskit_3d::Gpu,
	vessel: Vessel,
	nft: &Nft,
	frames: &[Frame],
	capture: usize,
	size: (u32, u32),
) -> Vec<u8> {
	let mut renderer = Renderer::new(gpu);
	let apply = |renderer: &mut Renderer, ops: Vec<leptoskit_3d::Op>| {
		let world = renderer.world_mut();
		world.apply(ops);
		for (asset, path) in world.take_loads() {
			let file = format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"));
			let bytes = std::fs::read(&file).unwrap_or_else(|error| panic!("{file}: {error}"));
			world.asset_loaded(asset, Ok(Arc::new(Asset::from_slice(&bytes).unwrap())));
		}
	};
	let scene = Scene::new(leptoskit_3d::SceneId(70));
	light_hunt(&scene, false);
	scene.push(leptoskit_3d::Op::SetBackdrop(
		leptoskit_3d::Backdrop::Color([0.16, 0.16, 0.17, 1.0]),
	));
	let mut rig = HuskRig::spawn(&scene, vessel, nft);
	let target = [
		frames[capture].pose.position.x as f32,
		(frames[capture].pose.position.y - 0.1) as f32,
		-frames[capture].pose.position.z as f32,
	];
	scene.push(leptoskit_3d::Op::SetCamera {
		transform: look_at([0.0; 3], target, [0.0, 1.0, 0.0]),
		fov_y: HUNT_FOV as f32,
		near: 0.05,
		far: 50.0,
	});
	apply(&mut renderer, scene.take_ops());
	for frame in frames.iter().take(capture + 1) {
		rig.place(&frame.pose);
		rig.animate(&scene, 1.0 / 60.0, frame.mood, frame.plight);
		apply(&mut renderer, scene.take_ops());
		renderer.advance(1.0 / 60.0);
	}
	renderer.render_to_rgba(size.0, size.1).unwrap()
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

/// The real renderer's proof sheet: every edition walking, and a leap in its
/// stages. Written outside the repository; ignored so a normal test run does
/// not need a GPU.
#[test]
#[ignore = "writes the renderer proof sheets; run with --ignored"]
fn creature_motion_proof_sheets() {
	let Some(gpu) = (match leptoskit_3d::Gpu::headless() {
		Ok(gpu) => Some(gpu),
		Err(error) if error.is_unavailable() => {
			eprintln!("skipping the proof sheets: {error}");
			None
		}
		Err(error) => panic!("{error}"),
	}) else {
		return;
	};
	let dir = std::env::var("REAPERS_MOTION_PROOF").map_or_else(
		|_| std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("motion"),
		std::path::PathBuf::from,
	);
	std::fs::create_dir_all(&dir).unwrap();
	let size = (480, 720);
	for (collection, nft) in editions() {
		let vessel = collection.vessel();
		// The nearest the hunt lets it come, so the sheet is at hunt scale.
		let radius = vessel.near_metres();
		let walk = walk_frames(vessel, radius, 240);
		// Four phases through the stride, once it has faded in.
		for (index, at) in [120, 150, 180, 210].into_iter().enumerate() {
			let pixels = capture(&gpu, vessel, &nft, &walk, at, size);
			save(
				&dir,
				&format!("walk_{}_{index}", collection.name()),
				&pixels,
				size,
			);
		}
		let leap = leap_frames(vessel, radius);
		// Gather, held tuck, reaching, extended, landing, recovered.
		for (index, at) in [9, 26, 40, 48, 54, 69].into_iter().enumerate() {
			let pixels = capture(&gpu, vessel, &nft, &leap, at, size);
			save(
				&dir,
				&format!("leap_{}_{index}", collection.name()),
				&pixels,
				size,
			);
		}
	}
}
