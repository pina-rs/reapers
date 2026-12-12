//! What a headset changes about a hunt: the session it runs, the controllers
//! it carries, and the marks that stand in for the panel's HUD.
//!
//! A headset has no touch screen and no visible page. The two modes are not
//! the same room: passthrough (`ImmersiveAr`) shows the real room behind the
//! scene, while virtual reality (`ImmersiveVr`) shows only what the game
//! draws. Furniture and the room's grid belong to the virtual room alone;
//! drawing them over passthrough would stand invented stone through a real
//! table. The cues here are always virtual: they are the sigil's next light,
//! the aim and the capture ring the panel would have drawn flat over the
//! camera.
//!
//! The controller contract is deliberately small. The trigger is an edge,
//! the squeeze is a hold, and the head is the aim. Nothing is remembered
//! across a lost controller, a lost track or a suspended app: a held squeeze
//! must be released and pressed again, and a trigger held through the gap is
//! not a press. That is what keeps a lost headset from firing into a room or
//! leaving ORB held after the player takes it off.

use leptoskit::scene3d::Blend;
use leptoskit::scene3d::Op;
use leptoskit::scene3d::Transform;
use leptoskit::scene3d::client::Scene;
use reapers_rules::HuntSim;
use reapers_rules::HuskPose;
use reapers_rules::HuskRing;
use reapers_rules::OrbStage;
use reapers_rules::RoomCellKind;
use reapers_rules::RoomGrid;
use reapers_rules::Vec3;
use reapers_world::ArPose;
use reapers_world::to_platform;

use crate::hunt::overlay::Sight;
use crate::hunt::overlay::ring_colour;
use crate::ink::ReaperInk;
use crate::render::camera::Point;
use crate::render::camera::look_at;
use crate::render::effects::FX_MODEL;
use crate::render::effects::tinted;
use crate::render::parts::HUSK_RELIQUARYSTACK;
use crate::render::print::Inking;
use crate::render::puppet::Puppet;
use crate::render::turn::axis_angle;
use crate::render::turn::sub;
use crate::render::turn::up_to;
use crate::render::viewmodel::glow;
use crate::theme::PAPER;
use crate::theme::Rgb;

/// How a hunt is being seen. It is not the same question as where the hunt is
/// played: a phone's camera picture, a headset's passthrough, a virtual
/// headset and an ordinary drawn scene each put different things in the room.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Presentation {
	/// A browser, a simulator, or a phone falling back to its sensors and a
	/// finger. The page draws the room.
	#[default]
	Flat,
	/// A phone's camera picture behind the scene.
	Camera,
	/// A headset's cameras showing the real room behind the scene.
	Passthrough,
	/// A headset showing a room the game draws.
	Vr,
}

impl Presentation {
	/// Whether this is a headset, where the page and its HUD are not seen.
	pub const fn is_headset(self) -> bool {
		matches!(self, Self::Passthrough | Self::Vr)
	}

	/// Whether the game must draw the room's furniture itself. Only a
	/// virtual headset has no real room behind the scene.
	pub const fn draws_furniture(self) -> bool {
		matches!(self, Self::Vr)
	}

	/// Whether the real room is visible, through a camera or passthrough.
	pub const fn shows_real_room(self) -> bool {
		matches!(self, Self::Camera | Self::Passthrough)
	}
}

/// One frame of the controller's two actions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons {
	pub trigger: bool,
	pub squeeze: bool,
}

/// Whether the squeeze in hand is a hold that began after the last release.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Hold {
	#[default]
	Idle,
	Held,
}

/// The controller's two actions, with every unsafe transition made safe.
///
/// The trigger is forwarded once per press. The squeeze is a level, and it
/// stays held only while it has risen since the controller was last released.
/// A controller that vanishes, a frame the platform cannot vouch for, a hunt
/// left, or an app sent to the background all release both, and the next
/// sight of a controller establishes a fresh baseline instead of replaying
/// what was held when it went.
#[derive(Clone, Debug, Default)]
pub struct Controls {
	/// Trigger presses waiting for the hunt's next tick.
	presses: u32,
	hold: Hold,
	previous: Option<Buttons>,
}

impl Controls {
	/// How many presses may wait for the hunt's tick. A stuck trigger or a
	/// replayed frame can never queue more than this.
	const MAX_PRESSES: u32 = 4;

	/// Takes one frame of controller state, or `None` when no controller is
	/// tracked. `allowed` is false while the hunt is not on screen or the
	/// head's own tracking is lost. The first frame establishes a baseline
	/// and never presses or holds.
	pub fn observe(&mut self, buttons: Option<Buttons>, allowed: bool) {
		let Some(buttons) = buttons.filter(|_| allowed) else {
			self.release();
			return;
		};
		let Some(previous) = self.previous else {
			self.previous = Some(buttons);
			return;
		};

		if buttons.trigger && !previous.trigger {
			self.presses = self.presses.saturating_add(1).min(Self::MAX_PRESSES);
		}

		self.hold = if !buttons.squeeze {
			Hold::Idle
		} else if !previous.squeeze {
			Hold::Held
		} else {
			self.hold
		};
		self.previous = Some(buttons);
	}

	/// Whether a trigger press is waiting. One press is answered once.
	pub fn take_press(&mut self) -> bool {
		let pressed = self.presses > 0;

		if pressed {
			self.presses -= 1;
		}

		pressed
	}

	/// Whether ORB should be held now.
	pub const fn squeeze(&self) -> bool {
		matches!(self.hold, Hold::Held)
	}

	/// Forgets every action: a lost track, a disconnected controller, a hunt
	/// left, or the app going off the screen.
	pub fn release(&mut self) {
		self.presses = 0;
		self.hold = Hold::Idle;
		self.previous = None;
	}
}

/// Everything a scene-space cue is placed from.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
	/// The hunt's origin in the scene: the platform position of the first
	/// tracked frame, where the hunt's axes are anchored for the whole fight.
	pub origin: [f32; 3],
	/// Where the player's eye is in the hunt's own frame.
	pub eye: Vec3,
	/// Where the head looks.
	pub pose: &'a ArPose,
	/// Whether the hunt is on screen and tracked well enough to show a cue.
	pub visible: bool,
}

impl Frame<'_> {
	/// A point in the hunt's frame, in the scene's.
	fn scene_point(&self, point: Vec3) -> Point {
		let [x, y, z] = to_platform(point);

		[
			self.origin[0] + x as f32,
			self.origin[1] + y as f32,
			self.origin[2] + z as f32,
		]
	}

	/// Where the eye is in the scene.
	fn eye_point(&self) -> Point {
		self.scene_point(self.eye)
	}
}

/// The scene-space marks a headset sees instead of the panel's HUD.
///
/// One effects model carries them all: the halo is the next sigil light or
/// the aim's reticle, the flare answers a target, and the ring is the light's
/// ring, the husk's state or the capture ring closing. They are spawned once
/// and moved, never created per frame.
pub struct Cues {
	fx: Puppet,
	spot: Rgb,
}

impl Cues {
	/// How long a cue takes to ease to a new place, in seconds.
	const EASE: f32 = 0.08;
	/// The parts this view never draws.
	const HIDDEN: [&str; 5] = [
		"fx_sparks_0",
		"fx_sparks_1",
		"fx_stream",
		"fx_tracer",
		"fx_shade",
	];
	/// How far ahead of the eye the aim's reticle hangs, in metres.
	const RETICLE_DISTANCE: f64 = 1.4;
	/// How far ahead of the player's origin a sigil light hangs, in metres.
	const SIGIL_DISTANCE: f64 = 1.8;

	/// Spawns the cue model in `scene`, in the reaper's print.
	pub fn spawn(scene: &Scene, spot: Rgb) -> Self {
		let mut fx = Puppet::spawn(scene, FX_MODEL, None);
		let inking = Inking::Reaper(ReaperInk::arm(spot));

		crate::render::print::print(scene, fx.node, FX_MODEL, &inking);

		for part in ["fx_halo", "fx_flare"] {
			scene.push(Op::SetBlend {
				node: fx.node,
				part: Some(part.to_owned()),
				blend: Blend::Additive,
			});
		}

		for part in Self::HIDDEN {
			fx.visible(scene, part, false);
		}

		fx.visible(scene, "fx_halo", false);
		fx.visible(scene, "fx_flare", false);
		fx.visible(scene, "fx_ring", false);
		Self { fx, spot }
	}

	/// Hides every cue.
	pub fn hide(&mut self, scene: &Scene) {
		for part in ["fx_halo", "fx_flare", "fx_ring"] {
			self.fx.visible(scene, part, false);
		}
	}

	/// Shows the sigil's next light where it hangs in the room: a halo and a
	/// ring that brighten as it fills. A closed sigil has no next light.
	pub fn sigil(
		&mut self,
		scene: &Scene,
		frame: &Frame<'_>,
		direction: Vec3,
		fill: f64,
		closed: bool,
	) {
		if !frame.visible || closed {
			self.hide(scene);
			return;
		}

		let at = frame.scene_point(direction * Self::SIGIL_DISTANCE);
		let eye = frame.eye_point();
		let facing = look_at(at, eye, [0.0, 1.0, 0.0]).rotation;
		let bright = fill.clamp(0.0, 1.0) as f32;
		let halo = Transform {
			translation: at,
			rotation: facing,
			scale: [0.12 + 0.09 * bright; 3],
		};

		self.fx.visible(scene, "fx_halo", true);
		self.fx.offset(scene, "fx_halo", halo, Self::EASE);
		self.fx
			.material(scene, "fx_halo", glow(0.25 + 0.7 * bright));

		let way = sub(eye, at);
		let ring = Transform {
			translation: at,
			rotation: up_to(way),
			scale: [0.18 + 0.10 * bright; 3],
		};
		self.fx.visible(scene, "fx_ring", true);
		self.fx.offset(scene, "fx_ring", ring, Self::EASE);
		self.fx.material(
			scene,
			"fx_ring",
			tinted(colour(self.spot), 0.35 + 0.6 * bright),
		);
		self.fx.visible(scene, "fx_flare", false);
	}

	/// A flare on what a press would strike, or none for a miss or a paused
	/// fight.
	fn show_flare(
		&mut self,
		scene: &Scene,
		at: Point,
		facing: [f32; 4],
		sight: Sight,
		paused: bool,
	) {
		let (flare, brightness) = match sight {
			Sight::Seal => (0.18, 0.9),
			Sight::On => (0.13, 0.7),
			Sight::TooFar => (0.07, 0.3),
			Sight::Off => (0.0, 0.0),
		};

		if flare > 0.0 && !paused {
			self.fx.visible(scene, "fx_flare", true);
			self.fx.offset(
				scene,
				"fx_flare",
				Transform {
					translation: at,
					rotation: facing,
					scale: [flare; 3],
				},
				Self::EASE,
			);
			self.fx.material(scene, "fx_flare", glow(brightness));
		} else {
			self.fx.visible(scene, "fx_flare", false);
		}
	}

	/// Shows what a fight would draw flat over the camera: an aim reticle,
	/// a flare on what a press would strike, and the ring that says what the
	/// husk is doing or how near the held ORB is to closing.
	pub fn fight(&mut self, scene: &Scene, frame: &Frame<'_>, sim: &HuntSim, paused: bool) {
		if !frame.visible {
			self.hide(scene);
			return;
		}

		let eye = frame.eye_point();
		let reticle = frame.scene_point(frame.eye + frame.pose.forward * Self::RETICLE_DISTANCE);
		let facing = look_at(reticle, eye, [0.0, 1.0, 0.0]).rotation;

		self.fx.visible(scene, "fx_halo", true);
		self.fx.offset(
			scene,
			"fx_halo",
			Transform {
				translation: reticle,
				rotation: facing,
				scale: [0.022; 3],
			},
			Self::EASE,
		);
		self.fx.material(scene, "fx_halo", glow(0.38));

		let sight = Sight::of(sim, frame.pose.forward);
		let husk = sim.pose();
		let at = frame.scene_point(husk.position);
		let seen = look_at(at, eye, [0.0, 1.0, 0.0]).rotation;

		self.show_flare(scene, at, seen, sight, paused);
		if paused {
			self.fx.visible(scene, "fx_ring", false);
			return;
		}

		let (ring, ring_tint, brightness) = if let Some(progress) = sim.orb_ring() {
			// The capture ring closes on the husk as ORB is held: the same
			// countdown the panel draws, read from the rules.
			(
				Transform {
					translation: at,
					rotation: up_to(sub(eye, at)),
					scale: [capture_radius(&husk, progress); 3],
				},
				PAPER,
				0.35 + 0.65 * progress.clamp(0.0, 1.0) as f32,
			)
		} else if let Some(orb) = sim.orb() {
			let pulse = match orb.stage {
				OrbStage::Flight | OrbStage::Missed => 0.35,
				OrbStage::Drawing | OrbStage::Falling => 0.55,
				OrbStage::Pulsing | OrbStage::Breath => 0.65 + 0.1 * orb.pulses as f32,
				OrbStage::Captured | OrbStage::BrokeFree => 0.9,
			};
			(
				Transform {
					translation: frame.scene_point(orb.target),
					rotation: up_to(sub(eye, frame.scene_point(orb.target))),
					scale: [orbit_radius(&husk, orb.stage) * (1.0 + 0.12 * orb.pulses as f32); 3],
				},
				if matches!(orb.stage, OrbStage::BrokeFree) {
					crate::theme::WOUND
				} else if matches!(orb.stage, OrbStage::Captured) {
					PAPER
				} else {
					crate::theme::ASH
				},
				pulse,
			)
		} else if sim.ring() != HuskRing::Open {
			let ground = frame.scene_point(Vec3::new(
				husk.position.x,
				husk.position.y - husk.half_height() * 0.95,
				husk.position.z,
			));
			(
				Transform {
					translation: ground,
					rotation: [0.0, 0.0, 0.0, 1.0],
					scale: [husk.half_width() as f32 * 1.15; 3],
				},
				ring_colour(sim.ring()),
				0.55,
			)
		} else {
			self.fx.visible(scene, "fx_ring", false);
			return;
		};

		self.fx.visible(scene, "fx_ring", true);
		self.fx.offset(scene, "fx_ring", ring, Self::EASE);
		self.fx
			.material(scene, "fx_ring", tinted(colour(ring_tint), brightness));
	}
}

/// The radius of the capture ring for a held ORB, in metres.
fn capture_radius(husk: &HuskPose, progress: f64) -> f32 {
	let closed = progress.clamp(0.0, 1.0) as f32;

	husk.half_width() as f32 * (0.35 + 0.65 * (1.0 - closed)).max(0.35)
}

/// The radius of a thrown orb's ring as it moves through its stages.
fn orbit_radius(husk: &HuskPose, stage: OrbStage) -> f32 {
	let width = husk.half_width() as f32;
	match stage {
		OrbStage::Flight => width * 0.55,
		OrbStage::Drawing => width * 0.4,
		OrbStage::Falling | OrbStage::Missed => width * 0.6,
		OrbStage::Pulsing | OrbStage::Breath => width * 0.75,
		OrbStage::Captured | OrbStage::BrokeFree => width * 0.9,
	}
}

/// The colour of the reaper's own light, for a print.
fn colour(rgb: Rgb) -> [f32; 3] {
	[
		f32::from(rgb.0) / 255.0,
		f32::from(rgb.1) / 255.0,
		f32::from(rgb.2) / 255.0,
	]
}

/// One rectangle of the room grid, a run of cells whose tops stand at the
/// same height in the same kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slab {
	pub x: i64,
	pub z: i64,
	pub width: i64,
	pub depth: i64,
	/// The bottom's height above the floor, in centimetres. A floor is a
	/// thin plate just under its own level; anything raised is solid from
	/// the floor to its top.
	pub bottom_centimetres: i64,
	/// The top's height above the floor, in centimetres.
	pub top_centimetres: i64,
}

impl Slab {
	/// How much floor this slab covers.
	pub const fn cells(&self) -> i64 {
		self.width * self.depth
	}
}

/// The room's grid, in stone. Only a virtual headset draws it: a passthrough
/// headset and a camera phone show the real room, and invented furniture
/// there would stand through what is actually there.
///
/// Every cell with a known top becomes a stone block. A floor is a thin
/// plate at its own level; a raised top is solid from the floor to its top,
/// so an altar or step rests on the ground instead of floating. Runs of
/// cells at the same height are merged before they are drawn, and the number
/// of blocks is bounded, so a large room costs a few dozen instances rather
/// than one per cell.
pub struct Terrain {
	blocks: Vec<Puppet>,
	grid: Option<RoomGrid>,
	origin: [f32; 3],
}

impl Terrain {
	/// `cube_0`'s authored turn about +Y in the built asset, in radians.
	/// It is cancelled on `cube_0` itself, before the root's non-uniform
	/// scale can turn it into a skew.
	const BLOCK_YAW: f32 = 0.04;
	/// The most stone instances a room may cost.
	const BUDGET: usize = 96;
	/// The middle of `block_0` in the model's own frame: the bottom crate's
	/// `cube_0` centre at -4.0 m, and the plinth bringing its geometry's
	/// middle to -4.055 m.
	const CENTRE_BELOW_ROOT: f32 = 4.055;
	/// The model node that carries the bottom crate's authored turn.
	const CUBE: &str = "cube_0";
	/// The authored size of `block_0`, in metres: the bottom `STOREYS[0]`
	/// crate at 2.3 x 1.66 x 1.76, with `_crate`'s plinth and lids reaching
	/// 2.50 x 1.89 x 1.96. Read from `art/blender/husks.py` and the built
	/// asset's `block_0` bounds.
	const EXTENT: [f32; 3] = [2.50, 1.89, 1.96];
	/// How thick a grounded floor plate is, in centimetres.
	const FLOOR_THICKNESS: i64 = 4;
	/// The model the stone is taken from: the reliquary stack, with every
	/// part but its bottom stone crate hidden.
	const MODEL: &str = "models/husk_reliquaryStack.glb";
	/// The one part left showing.
	const PART: &str = "block_0";

	/// An empty terrain, drawing nothing until a virtual room is accepted.
	pub const fn new() -> Self {
		Self {
			blocks: Vec::new(),
			grid: None,
			origin: [0.0; 3],
		}
	}

	/// Draws `grid` at the fixed `origin`, or does nothing when that is what
	/// is already drawn. Answers whether it rebuilt.
	pub fn sync(&mut self, scene: &Scene, grid: &RoomGrid, origin: [f32; 3]) -> bool {
		if self.grid.as_ref() == Some(grid)
			&& self.origin.map(f32::to_bits) == origin.map(f32::to_bits)
		{
			return false;
		}

		self.clear(scene);
		for slab in slabs(grid).into_iter().take(Self::BUDGET) {
			let mut block = Puppet::spawn(scene, Self::MODEL, None);
			for (_, parts) in HUSK_RELIQUARYSTACK {
				for part in *parts {
					if *part != Self::PART {
						block.visible(scene, part, false);
					}
				}
			}
			// The crate's own 0.04 rad turn is cancelled in its local frame,
			// before the root's non-uniform scale. Cancelling it on the root
			// would shear a wide, thin floor.
			block.offset(
				scene,
				Self::CUBE,
				Transform {
					rotation: axis_angle([0.0, 1.0, 0.0], -Self::BLOCK_YAW),
					..Transform::IDENTITY
				},
				0.0,
			);
			scene.push(Op::SetShadow {
				node: block.node,
				cast: false,
			});
			scene.push(Op::SetTransform {
				node: block.node,
				transform: block_transform(&slab, grid, origin),
			});
			self.blocks.push(block);
		}
		self.grid = Some(grid.clone());
		self.origin = origin;
		true
	}

	/// Removes every stone from the scene.
	pub fn clear(&mut self, scene: &Scene) {
		for block in self.blocks.drain(..) {
			block.remove(scene);
		}
		self.grid = None;
	}

	/// How many stone instances are currently drawn.
	pub const fn blocks(&self) -> usize {
		self.blocks.len()
	}
}

impl Default for Terrain {
	fn default() -> Self {
		Self::new()
	}
}

/// The place and size of one slab's stone, in the scene's own space.
///
/// The middle of a run is the middle of its first and last cell centres, not
/// a whole number of cells from the first: the first cell's centre is
/// already half a cell into the run. The hunt looks down +Z and the scene
/// down -Z, so the scene's turn about +Y is the grid's yaw negated. The
/// asset's own 0.04 rad `cube_0` turn is cancelled on that node before this
/// scale, never here where it would shear.
fn block_transform(slab: &Slab, grid: &RoomGrid, origin: [f32; 3]) -> Transform {
	let cell = RoomGrid::CELL_METRES as f32;
	let width = slab.width as f32 * cell;
	let depth = slab.depth as f32 * cell;
	let first = grid.centre_of(slab.x, slab.z);
	let last = grid.centre_of(slab.x + slab.width - 1, slab.z + slab.depth - 1);
	let centre = Vec3::new(
		f64::midpoint(first.x, last.x),
		0.0,
		f64::midpoint(first.z, last.z),
	);
	let bottom = (slab.bottom_centimetres - i64::from(grid.eye_height_centimetres)) as f32 / 100.0;
	let top = (slab.top_centimetres - i64::from(grid.eye_height_centimetres)) as f32 / 100.0;
	let height = (top - bottom).max(0.0);
	let scale = [
		width / Terrain::EXTENT[0],
		height / Terrain::EXTENT[1],
		depth / Terrain::EXTENT[2],
	];

	Transform {
		translation: [
			origin[0] + centre.x as f32,
			origin[1] + f32::midpoint(bottom, top) + Terrain::CENTRE_BELOW_ROOT * scale[1],
			origin[2] - centre.z as f32,
		],
		rotation: axis_angle([0.0, 1.0, 0.0], -(grid.yaw() as f32)),
		scale,
	}
}

/// Every rectangle of the room with a known top, merged by height and kind.
fn slabs(grid: &RoomGrid) -> Vec<Slab> {
	let width = i64::from(grid.width);
	let depth = i64::from(grid.depth);
	let floor = grid
		.levels_centimetres
		.first()
		.copied()
		.map_or(0, i64::from);
	let mut used = vec![false; grid.cell_count()];
	let mut slabs = Vec::new();

	for z in 0..depth {
		for x in 0..width {
			let index = grid.index_of(x, z);
			let cell = grid.cell_at(x, z);

			if used[index] || cell.kind == RoomCellKind::Unknown {
				continue;
			}

			let top = grid.top_centimetres_at(x, z);
			let key = (cell.kind, top);
			let mut across = 1;
			while x + across < width {
				let next = grid.index_of(x + across, z);
				if used[next]
					|| grid.cell_at(x + across, z).kind != key.0
					|| grid.top_centimetres_at(x + across, z) != key.1
				{
					break;
				}
				across += 1;
			}

			let mut down = 1;
			'rows: while z + down < depth {
				for step in 0..across {
					let next = grid.index_of(x + step, z + down);
					if used[next]
						|| grid.cell_at(x + step, z + down).kind != key.0
						|| grid.top_centimetres_at(x + step, z + down) != key.1
					{
						break 'rows;
					}
				}
				down += 1;
			}

			for row in 0..down {
				for column in 0..across {
					used[grid.index_of(x + column, z + row)] = true;
				}
			}

			slabs.push(Slab {
				x,
				z,
				width: across,
				depth: down,
				bottom_centimetres: if top > floor {
					floor
				} else {
					top - Terrain::FLOOR_THICKNESS
				},
				top_centimetres: top,
			});
		}
	}

	slabs
}

#[cfg(test)]
mod tests {
	use reapers_rules::RoomCell;

	use super::*;

	fn grid(levels: Vec<u8>, cells: Vec<u8>, width: u8, depth: u8) -> RoomGrid {
		RoomGrid::new(160, 0, 0, width, depth, width / 2, depth / 2, levels, cells)
	}

	fn turned_grid(
		levels: Vec<u8>,
		cells: Vec<u8>,
		width: u8,
		depth: u8,
		yaw: u8,
		player: (u8, u8),
	) -> RoomGrid {
		RoomGrid::new(160, 0, yaw, width, depth, player.0, player.1, levels, cells)
	}

	/// Where a point of `block_0`, in its own frame, lands in the scene,
	/// including the asset's own `cube_0` turn.
	fn stone_point(transform: &Transform, local: [f32; 3]) -> [f64; 3] {
		// The asset turns `cube_0` +0.04, and the terrain turns that node
		// -0.04 before the root's non-uniform scale. The two cancel first.
		let authored =
			crate::render::turn::rotate(axis_angle([0.0, 1.0, 0.0], Terrain::BLOCK_YAW), local);
		let cancelled =
			crate::render::turn::rotate(axis_angle([0.0, 1.0, 0.0], -Terrain::BLOCK_YAW), authored);
		let scaled = [
			cancelled[0] * transform.scale[0],
			cancelled[1] * transform.scale[1],
			cancelled[2] * transform.scale[2],
		];
		let turned = crate::render::turn::rotate(transform.rotation, scaled);

		[
			f64::from(transform.translation[0] + turned[0]),
			f64::from(transform.translation[1] + turned[1]),
			f64::from(transform.translation[2] + turned[2]),
		]
	}

	#[test]
	fn passthrough_camera_and_vr_are_told_apart() {
		assert!(!Presentation::Flat.is_headset());
		assert!(!Presentation::Flat.draws_furniture());
		assert!(!Presentation::Camera.is_headset());
		assert!(Presentation::Camera.shows_real_room());
		assert!(!Presentation::Camera.draws_furniture());
		assert!(Presentation::Passthrough.is_headset());
		assert!(Presentation::Passthrough.shows_real_room());
		assert!(
			!Presentation::Passthrough.draws_furniture(),
			"a real room never gets virtual furniture over it"
		);
		assert!(Presentation::Vr.is_headset());
		assert!(Presentation::Vr.draws_furniture());
		assert!(!Presentation::Vr.shows_real_room());
	}

	#[test]
	fn a_trigger_edge_fires_once_and_a_squeeze_holds_and_lets_go() {
		let mut controls = Controls::default();

		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(!controls.take_press(), "the first frame is a baseline");
		assert!(!controls.squeeze(), "a squeeze already held is not a press");

		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: false,
			}),
			true,
		);
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(controls.take_press());
		assert!(!controls.take_press(), "one press, one answer");
		assert!(controls.squeeze());

		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(
			!controls.take_press(),
			"a held trigger is not another press"
		);
		assert!(controls.squeeze());

		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: false,
			}),
			true,
		);
		assert!(!controls.squeeze());
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: false,
			}),
			true,
		);
		assert!(controls.take_press(), "released and pressed again");
	}

	#[test]
	fn a_lost_track_or_a_hidden_app_releases_the_squeeze_and_the_presses() {
		let mut controls = Controls::default();
		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: false,
			}),
			true,
		);
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(controls.squeeze());
		assert!(controls.take_press());

		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(!controls.take_press(), "a held trigger is not a press");
		controls.observe(None, true);
		assert!(!controls.squeeze(), "a lost controller lets go");
		assert!(!controls.take_press(), "and drops what waited");

		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: false,
			}),
			true,
		);
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			false,
		);
		assert!(!controls.squeeze(), "an off-screen app lets go");
		assert!(!controls.take_press());
	}

	#[test]
	fn a_controller_that_returns_held_does_not_replay_the_gap() {
		let mut controls = Controls::default();
		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: false,
			}),
			true,
		);
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(controls.take_press());
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(controls.squeeze());
		controls.observe(None, true);

		// The same trigger and squeeze are still in the player's hands when
		// the headset finds the controller again: neither may replay the
		// gap, and ORB must wait for a fresh squeeze.
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(
			!controls.take_press(),
			"a trigger held through the gap is not a press"
		);
		assert!(!controls.squeeze());
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: false,
			}),
			true,
		);
		assert!(!controls.squeeze());
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		assert!(controls.squeeze(), "a fresh squeeze is a fresh hold");
	}

	#[test]
	fn release_forgets_everything() {
		let mut controls = Controls::default();
		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: false,
			}),
			true,
		);
		controls.observe(
			Some(Buttons {
				trigger: true,
				squeeze: true,
			}),
			true,
		);
		controls.release();
		assert!(!controls.take_press());
		assert!(!controls.squeeze());
		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: true,
			}),
			true,
		);
		assert!(!controls.squeeze());
		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: false,
			}),
			true,
		);
		controls.observe(
			Some(Buttons {
				trigger: false,
				squeeze: true,
			}),
			true,
		);
		assert!(controls.squeeze());
	}

	#[test]
	fn slabs_merge_a_level_and_keep_its_elevations_apart() {
		let floor = RoomCell::walkable(0).byte();
		let step = RoomCell::obstacle(45).byte();
		let grid = grid(
			vec![0, 45],
			vec![
				floor, floor, floor, step, // row 0
				floor, floor, floor, step, // row 1
				step, step, step, step, // row 2
			],
			4,
			3,
		);
		let slabs = slabs(&grid);

		assert_eq!(slabs.len(), 3);
		assert!(
			slabs.iter().any(|slab| {
				slab.top_centimetres == 0
					&& slab.bottom_centimetres == -Terrain::FLOOR_THICKNESS
					&& slab.cells() == 6
			}),
			"a floor is a thin plate: {slabs:?}"
		);
		assert_eq!(
			slabs
				.iter()
				.filter(|slab| slab.top_centimetres == 48)
				.map(Slab::cells)
				.sum::<i64>(),
			6,
			"the obstacle is solid from the floor and rounds to its 8 cm step: {slabs:?}"
		);
		assert!(
			slabs
				.iter()
				.filter(|slab| slab.top_centimetres == 48)
				.all(|slab| slab.bottom_centimetres == 0),
			"{slabs:?}"
		);
	}

	#[test]
	fn unknown_cells_draw_nothing() {
		let floor = RoomCell::walkable(0).byte();
		let grid = grid(vec![0], vec![floor, 0, floor, 0], 2, 2);
		let slabs = slabs(&grid);

		assert_eq!(slabs.len(), 1);
		assert_eq!(slabs[0].cells(), 2);
		assert_eq!(slabs[0].bottom_centimetres, -Terrain::FLOOR_THICKNESS);
	}

	#[test]
	fn the_block_transform_stands_the_slab_at_its_level_and_origin() {
		let floor = RoomCell::walkable(0).byte();
		let grid = grid(vec![0], vec![floor; 4], 2, 2);
		let slab = Slab {
			x: 0,
			z: 0,
			width: 2,
			depth: 2,
			bottom_centimetres: -Terrain::FLOOR_THICKNESS,
			top_centimetres: 0,
		};
		let transform = block_transform(&slab, &grid, [1.0, 1.6, -2.0]);

		assert!((transform.scale[0] - 0.2 / Terrain::EXTENT[0]).abs() < 1e-4);
		assert!((transform.scale[2] - 0.2 / Terrain::EXTENT[2]).abs() < 1e-4);
		assert!(transform.translation[1] < 1.6, "the top is at the floor");
		let top = transform.translation[1]
			+ (Terrain::EXTENT[1] / 2.0 - Terrain::CENTRE_BELOW_ROOT) * transform.scale[1];
		let floor = 1.6 - f64::from(grid.eye_height_centimetres) / 100.0;
		assert!(
			(f64::from(top) - floor).abs() < 1e-4,
			"the stone's top is {top}, not the floor's {floor}: {transform:?}"
		);
		assert!(transform.translation[0].is_finite());
		assert!(transform.translation[2].is_finite());
	}

	/// A turned 8 m by 0.4 m slab at a non-zero origin: every top corner is
	/// exactly on the grid's own corners, the stone is solid down to the
	/// floor, and the crate's 0.04 rad turn is cancelled in its local frame
	/// before the root's non-uniform scale, never on the root where a long,
	/// thin floor would shear.
	#[test]
	fn a_turned_non_square_slab_stands_exactly_on_its_cells() {
		let floor = RoomCell::walkable(0).byte();
		let grid = turned_grid(vec![0, 75], vec![floor; 81 * 81], 81, 81, 37, (40, 40));
		let slab = Slab {
			x: 0,
			z: 30,
			width: 80,
			depth: 4,
			bottom_centimetres: 0,
			top_centimetres: 75,
		};
		let origin = [3.0, 1.5, -2.0];
		let transform = block_transform(&slab, &grid, origin);
		let first = grid.centre_of(slab.x, slab.z);
		let last = grid.centre_of(slab.x + slab.width - 1, slab.z + slab.depth - 1);
		let middle = Vec3::new(
			f64::midpoint(first.x, last.x),
			0.0,
			f64::midpoint(first.z, last.z),
		);
		let half_width = slab.width as f64 * RoomGrid::CELL_METRES / 2.0;
		let half_depth = slab.depth as f64 * RoomGrid::CELL_METRES / 2.0;
		let top = (75.0 - f64::from(grid.eye_height_centimetres)) / 100.0;
		let corners = [
			(-half_width, -half_depth),
			(half_width, -half_depth),
			(half_width, half_depth),
			(-half_width, half_depth),
		];
		let expected: Vec<[f64; 3]> = corners
			.iter()
			.map(|(across, ahead)| {
				let offset = grid.world_direction(Vec3::new(*across, 0.0, *ahead));
				[
					f64::from(origin[0]) + middle.x + offset.x,
					f64::from(origin[1]) + top,
					f64::from(origin[2]) - middle.z - offset.z,
				]
			})
			.collect();
		let top_local = -Terrain::CENTRE_BELOW_ROOT + Terrain::EXTENT[1] / 2.0;
		let half_x = Terrain::EXTENT[0] / 2.0;
		let half_z = Terrain::EXTENT[2] / 2.0;
		let drawn = [
			stone_point(&transform, [half_x, top_local, half_z]),
			stone_point(&transform, [half_x, top_local, -half_z]),
			stone_point(&transform, [-half_x, top_local, half_z]),
			stone_point(&transform, [-half_x, top_local, -half_z]),
		];
		for want in expected {
			let (nearest, away) = drawn
				.iter()
				.map(|got| {
					let away = (0..3)
						.map(|axis| (got[axis] - want[axis]).powi(2))
						.sum::<f64>()
						.sqrt();
					(got, away)
				})
				.min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
				.expect("four stone corners");

			assert!(
				away < 1e-4,
				"{nearest:?} is {away} m from the grid corner {want:?}"
			);
		}

		let bottom = f64::from(origin[1]) + (0.0 - f64::from(grid.eye_height_centimetres)) / 100.0;
		let bottom_local = -Terrain::CENTRE_BELOW_ROOT - Terrain::EXTENT[1] / 2.0;
		for (x, z) in [
			(half_x, half_z),
			(half_x, -half_z),
			(-half_x, half_z),
			(-half_x, -half_z),
		] {
			let point = stone_point(&transform, [x, bottom_local, z]);
			assert!(
				(point[1] - bottom).abs() < 1e-4,
				"the stone floats at {point:?}, floor is {bottom}"
			);
		}

		assert!((transform.scale[0] * Terrain::EXTENT[0] - 8.0).abs() < 1e-4);
		assert!((transform.scale[2] * Terrain::EXTENT[2] - 0.4).abs() < 1e-4);
		let turned = axis_angle([0.0, 1.0, 0.0], -(grid.yaw() as f32));
		for (got, want) in transform.rotation.iter().zip(turned) {
			assert!(
				(got - want).abs() < 1e-6,
				"{:?} is not {turned:?}",
				transform.rotation
			);
		}
	}

	#[test]
	fn the_capture_ring_only_closes() {
		let husk = HuskPose::new(
			reapers_rules::Vessel::Penguin,
			reapers_rules::Vec3::new(0.0, 0.0, 0.0),
			0.0,
		);
		let mut last = f32::INFINITY;
		for progress in [0.0, 0.25, 0.5, 0.75, 1.0] {
			let radius = capture_radius(&husk, progress);
			assert!(radius <= last, "{radius} grew at {progress}");
			last = radius;
		}
		assert!(last > 0.0);
	}

	#[test]
	fn cues_are_scene_ops_on_the_effects_model_and_go_quiet() {
		let key = crate::render::scene::Key::Fixed("test-headset-cues");
		crate::render::scene::forget(key);
		let scene = crate::render::scene::scene(key);
		let mut cues = Cues::spawn(scene.ops(), crate::theme::PAPER);
		let pose = ArPose::AHEAD;
		let frame = Frame {
			origin: [0.0, 1.6, 0.0],
			eye: Vec3::ZERO,
			pose: &pose,
			visible: true,
		};
		cues.sigil(scene.ops(), &frame, Vec3::FORWARD, 0.5, false);
		scene.flush();

		let sent = scene.sent();
		assert!(sent.iter().any(|op| {
			matches!(
				op,
				Op::SetPartVisible {
					part,
					visible: true,
					..
				} if part == "fx_halo"
			)
		}));
		assert!(sent.iter().any(|op| {
			matches!(
				op,
				Op::SetPartOffset { part, .. } if part == "fx_halo" || part == "fx_ring"
			)
		}));

		cues.hide(scene.ops());
		scene.flush();
		let sent = scene.sent();
		assert!(sent.iter().any(|op| {
			matches!(
				op,
				Op::SetPartVisible {
					part,
					visible: false,
					..
				} if part == "fx_ring"
			)
		}));
		crate::render::scene::forget(key);
	}

	#[test]
	fn terrain_reuses_only_block_0_and_stays_out_of_passthrough() {
		assert!(!Presentation::Passthrough.draws_furniture());
		assert!(!Presentation::Camera.draws_furniture());

		let key = crate::render::scene::Key::Fixed("test-headset-terrain");
		crate::render::scene::forget(key);
		let scene = crate::render::scene::scene(key);
		let floor = RoomCell::walkable(0).byte();
		let grid = grid(vec![0], vec![floor; 4], 2, 2);
		let mut terrain = Terrain::new();

		assert!(terrain.sync(scene.ops(), &grid, [0.0, 1.6, 0.0]));
		assert!(!terrain.sync(scene.ops(), &grid, [0.0, 1.6, 0.0]));
		assert!(terrain.blocks() > 0);
		scene.flush();

		let sent = scene.sent();
		assert!(
			sent.iter()
				.any(|op| matches!(op, Op::LoadAsset { path, .. } if path == Terrain::MODEL))
		);
		assert!(sent.iter().any(|op| {
			matches!(
				op,
				Op::SetPartVisible {
					part,
					visible: false,
					..
				} if part == "panel_0_0"
			)
		}));
		assert!(sent.iter().all(|op| {
			!matches!(
				op,
				Op::SetPartVisible {
					part,
					visible: false,
					..
				} if part == Terrain::PART
			)
		}));
		let cancel = axis_angle([0.0, 1.0, 0.0], -Terrain::BLOCK_YAW);
		assert!(sent.iter().any(|op| {
			matches!(
				op,
				Op::SetPartOffset {
					part,
					offset,
					seconds,
					..
				} if part == Terrain::CUBE
					&& seconds.to_bits() == 0
					&& offset.rotation.map(f32::to_bits) == cancel.map(f32::to_bits)
			)
		}));
		assert!(sent.iter().any(|op| matches!(op, Op::SetTransform { .. })));

		terrain.clear(scene.ops());
		assert_eq!(terrain.blocks(), 0);
		scene.flush();
		crate::render::scene::forget(key);
	}
}
