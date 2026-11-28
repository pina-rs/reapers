//! Where the stage's camera stands, and the small amount of 3D arithmetic
//! the views need to place things: the host does the rest.

use leptoskit::scene3d::Op;
use leptoskit::scene3d::Transform;
use reapers_rules::ReaperClass;
use reapers_rules::WeaponKind;

/// A point or a direction, in metres: right-handed, +Y up, as glTF and the
/// renderer have it.
pub type Point = [f32; 3];

fn sub(a: Point, b: Point) -> Point {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
	[
		a[1] * b[2] - a[2] * b[1],
		a[2] * b[0] - a[0] * b[2],
		a[0] * b[1] - a[1] * b[0],
	]
}

fn normalized(a: Point) -> Point {
	let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
	if length > 1e-9 {
		[a[0] / length, a[1] / length, a[2] / length]
	} else {
		[0.0, 0.0, 1.0]
	}
}

/// The rotation, as `[x, y, z, w]`, whose axes are the columns `x`, `y` and
/// `z` of an orthonormal basis.
pub fn quaternion_from_axes(x: Point, y: Point, z: Point) -> [f32; 4] {
	let trace = x[0] + y[1] + z[2];
	let [qx, qy, qz, qw] = if trace > 0.0 {
		let s = (trace + 1.0).sqrt() * 2.0;
		[
			(y[2] - z[1]) / s,
			(z[0] - x[2]) / s,
			(x[1] - y[0]) / s,
			0.25 * s,
		]
	} else if x[0] > y[1] && x[0] > z[2] {
		let s = (1.0 + x[0] - y[1] - z[2]).sqrt() * 2.0;
		[
			0.25 * s,
			(y[0] + x[1]) / s,
			(z[0] + x[2]) / s,
			(y[2] - z[1]) / s,
		]
	} else if y[1] > z[2] {
		let s = (1.0 + y[1] - x[0] - z[2]).sqrt() * 2.0;
		[
			(y[0] + x[1]) / s,
			0.25 * s,
			(z[1] + y[2]) / s,
			(z[0] - x[2]) / s,
		]
	} else {
		let s = (1.0 + z[2] - x[0] - y[1]).sqrt() * 2.0;
		[
			(z[0] + x[2]) / s,
			(z[1] + y[2]) / s,
			0.25 * s,
			(x[1] - y[0]) / s,
		]
	};
	let length = (qx * qx + qy * qy + qz * qz + qw * qw).sqrt();
	[qx / length, qy / length, qz / length, qw / length]
}

/// A camera at `eye` looking at `target`, with `up` as near its up as the
/// view allows: a viewer looks down its own −Z.
pub fn look_at(eye: Point, target: Point, up: Point) -> Transform {
	let back = normalized(sub(eye, target));
	let mut right = cross(up, back);
	if right.iter().all(|value| value.abs() < 1e-6) {
		right = [1.0, 0.0, 0.0];
	}
	let right = normalized(right);
	let true_up = cross(back, right);
	Transform::from_translation(eye[0], eye[1], eye[2])
		.with_rotation(quaternion_from_axes(right, true_up, back))
}

/// Where the camera looks on a reaper: about chest height.
pub const STAGE_TARGET: Point = [0.0, 1.42, 0.0];

/// How far back the camera stands for the whole figure, and for the
/// studio's animations, which need room for a lunge.
pub const STAGE_DISTANCE: f32 = 8.4;
pub const STUDIO_DISTANCE: f32 = 7.6;

/// Where the sanctum's camera stands for its hero: close, and nearly level
/// with the reaper's middle. The 30° lens then holds -0.28 m to 3.37 m, so
/// the bound reaper and the tallest thing it holds stand up to about 400 pt
/// tall in the sanctum's 52vh stage, whole, and a little above the eye (art
/// bible §9).
///
/// The Second Ink models hang below the floor: a hem reaches -0.1 m, the
/// Harvester's scythe butt -0.25 m, and the Ferryman's lantern pole 3.3 m.
/// At 5.5 m the stage cut the robe off at the bottom.
pub const HERO_DISTANCE: f32 = 6.8;

/// How far back the sanctum stands when the hero holds the chain whip. Its
/// ground trail is the widest thing any reaper carries: the silhouette it
/// makes is 2.8 m across at its resting turn, so at 6.8 m it runs off both
/// sides of a 360 pt stage even when the camera looks along it. The extra
/// 0.6 m, with [`CHAIN_WHIP_HERO_TARGET`], holds the whole trail with a
/// measured margin of at least 8 px on that stage. Every other weapon keeps
/// [`HERO_DISTANCE`].
pub const CHAIN_WHIP_HERO_DISTANCE: f32 = 7.4;
const HERO_EYE: f32 = 1.34;
const HERO_TARGET: Point = [0.0, 1.53, 0.0];

/// Where the sanctum's camera looks when the hero holds the chain whip: the
/// trail hangs to the reaper's left, so the camera centres between the body
/// and the trail, 0.34 m left and 0.20 m in front of the chest. Measured
/// from the idle silhouette over a full turn; the ordinary hero target
/// would leave the trail at the stage's edge.
const CHAIN_WHIP_HERO_TARGET: Point = [-0.34, 1.53, 0.20];

/// How far back the sanctum stands for a hero holding `weapon`.
pub const fn hero_distance(weapon: WeaponKind) -> f32 {
	if matches!(weapon, WeaponKind::ChainWhip) {
		CHAIN_WHIP_HERO_DISTANCE
	} else {
		HERO_DISTANCE
	}
}

/// The stage's lens: 30° tall.
pub const STAGE_FOV: f32 = 30.0 * std::f32::consts::PI / 180.0;

/// How high a reaper's face stands at rest, in metres, before stature. The
/// rig's joints are posed by its clips, so the face is where the idle puts
/// it.
pub const FACE_HEIGHT: f32 = 1.92;

/// The face's camera offset at `turn`: in front, a little below, and for the
/// Harvester well below, to clear its drooping hat brim. The face looks
/// along +Z.
pub fn face_orbit(turn: f32, calling: ReaperClass) -> Point {
	let under_hat = calling == ReaperClass::Harvester;
	let distance = if under_hat { 1.15 } else { 1.25 };
	[
		turn.sin() * distance,
		if under_hat { -0.6 } else { -0.04 },
		turn.cos() * distance,
	]
}

/// The stage's camera, turned `turn` radians round the reaper, at
/// `distance`, or close on the face of a reaper of `calling` standing
/// `stature` times its height.
pub fn stage_camera(turn: f32, distance: f32, face: Option<(ReaperClass, f32)>) -> Op {
	let (eye, target) = match face {
		Some((calling, stature)) => {
			let face = [0.0, FACE_HEIGHT * stature, 0.0];
			let offset = face_orbit(turn, calling);
			(
				[
					face[0] + offset[0],
					face[1] + offset[1],
					face[2] + offset[2],
				],
				face,
			)
		}
		None => {
			(
				[
					turn.sin() * distance,
					STAGE_TARGET[1] - 0.75,
					turn.cos() * distance,
				],
				STAGE_TARGET,
			)
		}
	};
	Op::SetCamera {
		transform: look_at(eye, target, [0.0, 1.0, 0.0]),
		fov_y: if face.is_some() {
			STAGE_FOV * 1.4
		} else {
			STAGE_FOV
		},
		near: 0.05,
		far: 40.0,
	}
}

/// The sanctum's camera, turned `turn` radians round its hero, at
/// `distance`, looking at the balance point for `weapon`.
pub fn hero_camera(turn: f32, distance: f32, weapon: WeaponKind) -> Op {
	let target = if matches!(weapon, WeaponKind::ChainWhip) {
		CHAIN_WHIP_HERO_TARGET
	} else {
		HERO_TARGET
	};
	let eye = [turn.sin() * distance, HERO_EYE, turn.cos() * distance];
	Op::SetCamera {
		transform: look_at(eye, target, [0.0, 1.0, 0.0]),
		fov_y: STAGE_FOV,
		near: 0.05,
		far: 40.0,
	}
}

/// Rotates `vector` by the unit quaternion `rotation`.
pub fn rotate(rotation: [f32; 4], vector: Point) -> Point {
	let axis = [rotation[0], rotation[1], rotation[2]];
	let scalar = rotation[3];
	let once = cross(axis, vector);
	let twice = cross(axis, once);
	[0, 1, 2].map(|i| vector[i] + 2.0 * (scalar * once[i] + twice[i]))
}

#[cfg(test)]
mod tests {
	use std::f32::consts::FRAC_PI_2;

	use super::*;

	fn close(a: Point, b: Point) {
		for axis in 0..3 {
			assert!((a[axis] - b[axis]).abs() < 1e-5, "{a:?} != {b:?}");
		}
	}

	#[test]
	fn a_camera_looks_down_its_own_minus_z_at_its_target() {
		let transform = look_at([3.0, 2.0, 4.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]);
		let forward = rotate(transform.rotation, [0.0, 0.0, -1.0]);
		close(forward, normalized([-3.0, -1.0, -4.0]));
		let up = rotate(transform.rotation, [0.0, 1.0, 0.0]);
		assert!(up[1] > 0.9);
		let right = rotate(transform.rotation, [1.0, 0.0, 0.0]);
		assert!(right[1].abs() < 1e-5, "the horizon stays level");
	}

	#[test]
	fn looking_straight_down_still_has_an_answer() {
		let transform = look_at([0.0, 5.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
		close(
			rotate(transform.rotation, [0.0, 0.0, -1.0]),
			[0.0, -1.0, 0.0],
		);
	}

	#[test]
	fn the_face_camera_looks_from_the_front_and_clears_the_harvester_s_brim() {
		close(face_orbit(0.0, ReaperClass::Harvester), [0.0, -0.6, 1.15]);
		close(
			face_orbit(FRAC_PI_2, ReaperClass::Ferryman),
			[1.25, -0.04, 0.0],
		);
	}

	#[test]
	fn the_stage_camera_stands_in_front_of_the_reaper_below_its_chest() {
		let Op::SetCamera { transform, .. } = stage_camera(0.0, STAGE_DISTANCE, None) else {
			unreachable!()
		};
		close(transform.translation, [0.0, 0.67, 8.4]);
		let forward = rotate(transform.rotation, [0.0, 0.0, -1.0]);
		assert!(forward[2] < -0.99 && forward[1] > 0.0);
	}

	#[test]
	fn the_hero_camera_stands_closer_and_nearly_level() {
		let Op::SetCamera { transform, .. } = hero_camera(0.0, HERO_DISTANCE, WeaponKind::Scythe)
		else {
			unreachable!()
		};
		close(transform.translation, [0.0, HERO_EYE, HERO_DISTANCE]);
		const { assert!(HERO_DISTANCE < STAGE_DISTANCE * 0.85) };
		let forward = rotate(transform.rotation, [0.0, 0.0, -1.0]);
		assert!(forward[1] > 0.0 && forward[1] < 0.05, "{forward:?}");
		assert!(
			forward[0].abs() < 1e-5,
			"an ordinary weapon is centred on the body"
		);
	}

	#[test]
	fn the_chain_whip_camera_stands_back_and_looks_toward_its_trail() {
		assert_eq!(hero_distance(WeaponKind::ChainWhip), 7.4);
		for weapon in WeaponKind::ALL {
			if weapon == WeaponKind::ChainWhip {
				continue;
			}
			assert_eq!(
				hero_distance(weapon),
				HERO_DISTANCE,
				"{weapon:?} keeps the common framing"
			);
		}
		let Op::SetCamera { transform, .. } = hero_camera(
			0.0,
			hero_distance(WeaponKind::ChainWhip),
			WeaponKind::ChainWhip,
		) else {
			unreachable!()
		};
		close(
			transform.translation,
			[0.0, HERO_EYE, CHAIN_WHIP_HERO_DISTANCE],
		);
		let forward = rotate(transform.rotation, [0.0, 0.0, -1.0]);
		assert!(
			forward[0] < -0.01,
			"the camera looks left, where the trail hangs: {forward:?}"
		);
	}
}
