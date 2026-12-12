//! Everything drawn flat over the hunt that is anchored to the world: the
//! sigil hung in the room, the seals on the husk, the reap arc, the mark of each strike, and
//! where to look when the husk is out of view. The Flutter `VeilBackdrop`,
//! `SigilPainter` and `HuntHudPainter`, drawn as one `Vector`.
//!
//! It reads the rules and the pose and decides nothing. Points are placed
//! in the view's own units (the screen's layout size), rounded to a whole
//! unit, so that a still view draws exactly the same picture.

use std::f64::consts::FRAC_PI_2;
use std::f64::consts::PI;
use std::f64::consts::TAU;

use leptoskit::native::vector::PathCommand;
use leptoskit::native::vector::Point;
use leptoskit::prelude::*;
use reapers_rules::Footing;
use reapers_rules::HuntPhase;
use reapers_rules::HuntRules;
use reapers_rules::HuntSim;
use reapers_rules::HuskMotionState;
use reapers_rules::HuskPose;
use reapers_rules::HuskRing;
use reapers_rules::RoomGrid;
use reapers_rules::SeededRandom;
use reapers_rules::SigilTrace;
use reapers_rules::Vec3;
use reapers_world::ArPose;

use crate::render::gait::smooth;
use crate::theme::PAPER;
use crate::theme::Rgb;
use crate::theme::WOUND;

/// The view: its size in layout units, how it is pointed, its lens, and
/// where its eye is.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
	pub width: f64,
	pub height: f64,
	pub pose: ArPose,
	pub fov: f64,
	/// Where the eye is in the hunt's frame, when the platform draws the
	/// scene over its camera picture from wherever the phone really is: the
	/// room was charted around the first picture's eye, and the player can
	/// have moved since. What is anchored to the world — a husk, its seals,
	/// the room's grid — is drawn from here, so it sits where the camera
	/// shows it. Zero, and immaterial, in a scene the game draws itself.
	pub eye: Vec3,
}

impl Lens {
	fn aspect(&self) -> f64 {
		self.width / self.height
	}

	/// Where `direction` falls on the screen, or `None` behind the player.
	pub fn place(&self, direction: Vec3) -> Option<(f64, f64)> {
		self.pose
			.project(direction, self.fov, self.aspect())
			.map(|(x, y)| {
				(
					f64::midpoint(x, 1.0) * self.width,
					(1.0 - y) / 2.0 * self.height,
				)
			})
	}

	/// Where the point `point`, anchored to the hunt's world, falls on the
	/// screen as the eye sees it, or `None` behind it. The camera the
	/// platform draws with stands at the eye, not at the hunt's origin, so
	/// this — and not [`place`](Self::place) — is where a husk, a seal or a
	/// line of the room's grid is drawn once the player has moved.
	pub fn place_point(&self, point: Vec3) -> Option<(f64, f64)> {
		self.place(point - self.eye)
	}

	fn centre(&self) -> (f64, f64) {
		(self.width / 2.0, self.height / 2.0)
	}
}

/// A flat drawing being put together.
#[derive(Default)]
pub struct Sketch {
	paths: Vec<VectorPath>,
}

pub(crate) fn colour(rgb: Rgb, alpha: f64) -> Color {
	Color::rgba(
		rgb.0,
		rgb.1,
		rgb.2,
		(alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
	)
}

#[inline]
fn unit(value: f64) -> f32 {
	value.round() as f32
}

/// Exact 4-segment cubic Bézier factor for a circle: `4/3 * tan(pi/8)`.
const CIRCLE_KAPPA: f32 = 0.552_284_8;

impl Sketch {
	fn push_path(&mut self, data: PathData, fill: Option<Color>, stroke: Option<(Color, f64)>) {
		let mut path = VectorPath::new(data);
		if let Some(fill) = fill {
			path = path.fill(fill);
		}
		if let Some((paint, width)) = stroke
			&& let Ok(stroke) = Stroke::new(paint, width as f32)
		{
			path = path.stroke(stroke.round());
		}
		self.paths.push(path);
	}

	/// One path through `commands`, filled and edged as asked: many shapes
	/// in one path cost one draw.
	pub(crate) fn push_commands(
		&mut self,
		commands: Vec<PathCommand>,
		fill: Option<Color>,
		stroke: Option<(Color, f64)>,
	) {
		if commands.is_empty() {
			return;
		}
		if let Ok(data) = PathData::from_commands(commands) {
			self.push_path(data, fill, stroke);
		}
	}

	/// A circle added to `commands`, to be drawn with whatever else they
	/// hold.
	#[inline]
	pub(crate) fn append_circle(commands: &mut Vec<PathCommand>, x: f64, y: f64, radius: f64) {
		let cx = unit(x);
		let cy = unit(y);
		let r = radius.max(0.5) as f32;
		let k = r * CIRCLE_KAPPA;
		commands.push(PathCommand::MoveTo(Point::new(cx - r, cy)));
		commands.push(PathCommand::CubicTo {
			control1: Point::new(cx - r, cy - k),
			control2: Point::new(cx - k, cy - r),
			to: Point::new(cx, cy - r),
		});
		commands.push(PathCommand::CubicTo {
			control1: Point::new(cx + k, cy - r),
			control2: Point::new(cx + r, cy - k),
			to: Point::new(cx + r, cy),
		});
		commands.push(PathCommand::CubicTo {
			control1: Point::new(cx + r, cy + k),
			control2: Point::new(cx + k, cy + r),
			to: Point::new(cx, cy + r),
		});
		commands.push(PathCommand::CubicTo {
			control1: Point::new(cx - k, cy + r),
			control2: Point::new(cx - r, cy + k),
			to: Point::new(cx - r, cy),
		});
		commands.push(PathCommand::Close);
	}

	pub(crate) fn dot(&mut self, at: (f64, f64), radius: f64, paint: Color) {
		let mut commands = Vec::with_capacity(6);
		Self::append_circle(&mut commands, at.0, at.1, radius);
		self.push_commands(commands, Some(paint), None);
	}

	/// A dot at each of `centres`, all drawn as one path.
	pub(crate) fn dots(
		&mut self,
		centres: impl IntoIterator<Item = (f64, f64)>,
		radius: f64,
		paint: Color,
	) {
		let iter = centres.into_iter();
		let (lower, _) = iter.size_hint();
		let mut commands = Vec::with_capacity(lower * 6);
		for at in iter {
			Self::append_circle(&mut commands, at.0, at.1, radius);
		}
		self.push_commands(commands, Some(paint), None);
	}

	pub(crate) fn ring(&mut self, at: (f64, f64), radius: f64, paint: Color, width: f64) {
		let mut commands = Vec::with_capacity(6);
		Self::append_circle(&mut commands, at.0, at.1, radius);
		self.push_commands(commands, None, Some((paint, width)));
	}

	/// The part of a ring with radii `rx` and `ry`, lying round something,
	/// that is not behind it: open at the back, over the third of it that
	/// what it rings stands in front of.
	fn round_it(&mut self, at: (f64, f64), (rx, ry): (f64, f64), paint: Color, width: f64) {
		const PARTS: usize = 3;
		const FROM: f64 = -TAU / 12.0;
		const STEP: f64 = TAU * 2.0 / 3.0 / PARTS as f64;
		let point = |x: f64, y: f64| Point::new((at.0 + x * rx) as f32, (at.1 + y * ry) as f32);
		let pull = (4.0 / 3.0) * (STEP / 4.0).tan();
		let mut commands = Vec::with_capacity(1 + PARTS);
		commands.push(PathCommand::MoveTo(point(FROM.cos(), FROM.sin())));
		for part in 0..PARTS {
			let start = FROM + STEP * part as f64;
			let end = start + STEP;
			commands.push(PathCommand::CubicTo {
				control1: point(
					start.cos() - pull * start.sin(),
					start.sin() + pull * start.cos(),
				),
				control2: point(end.cos() + pull * end.sin(), end.sin() - pull * end.cos()),
				to: point(end.cos(), end.sin()),
			});
		}
		self.push_commands(commands, None, Some((paint, width)));
	}

	/// An arc of `sweep` radians from `start`, clockwise on the screen, with
	/// 0 at three o'clock.
	pub(crate) fn arc(
		&mut self,
		at: (f64, f64),
		radius: f64,
		start: f64,
		sweep: f64,
		paint: Color,
		width: f64,
	) {
		if sweep.abs() < 1e-3 {
			return;
		}
		if sweep.abs() >= TAU - 1e-3 {
			self.ring(at, radius, paint, width);
			return;
		}
		// Split into <= 90-degree cubic Bézier segments (max 4 segments),
		// avoiding string formatting and SVG path parsing altogether.
		let segments = ((sweep.abs() / FRAC_PI_2).ceil() as usize).clamp(1, 4);
		let step = sweep / segments as f64;
		let alpha = (4.0 / 3.0) * (step / 4.0).tan();
		let mut commands = Vec::with_capacity(1 + segments);
		let mut angle = start;
		let (mut sy, mut cx) = angle.sin_cos();
		commands.push(PathCommand::MoveTo(Point::new(
			(at.0 + radius * cx) as f32,
			(at.1 + radius * sy) as f32,
		)));
		for _ in 0..segments {
			let next = angle + step;
			let (nsy, ncx) = next.sin_cos();
			let p0x = at.0 + radius * cx;
			let p0y = at.1 + radius * sy;
			let p3x = at.0 + radius * ncx;
			let p3y = at.1 + radius * nsy;
			let c1x = p0x - alpha * radius * sy;
			let c1y = p0y + alpha * radius * cx;
			let c2x = p3x + alpha * radius * nsy;
			let c2y = p3y - alpha * radius * ncx;
			commands.push(PathCommand::CubicTo {
				control1: Point::new(c1x as f32, c1y as f32),
				control2: Point::new(c2x as f32, c2y as f32),
				to: Point::new(p3x as f32, p3y as f32),
			});
			angle = next;
			cx = ncx;
			sy = nsy;
		}
		self.push_commands(commands, None, Some((paint, width)));
	}

	pub(crate) fn line(&mut self, from: (f64, f64), to: (f64, f64), paint: Color, width: f64) {
		if let Ok(data) = PathData::line(
			Point::new(unit(from.0), unit(from.1)),
			Point::new(unit(to.0), unit(to.1)),
		) {
			self.push_path(data, None, Some((paint, width)));
		}
	}

	/// A small surface patch, already projected from its world-space corners.
	pub(crate) fn patch(&mut self, points: &[(f64, f64)], paint: Color) {
		if points.len() < 3 {
			return;
		}
		let mut commands = Vec::with_capacity(points.len() + 1);
		for (index, &(x, y)) in points.iter().enumerate() {
			let pt = Point::new(unit(x), unit(y));
			commands.push(if index == 0 {
				PathCommand::MoveTo(pt)
			} else {
				PathCommand::LineTo(pt)
			});
		}
		commands.push(PathCommand::Close);
		self.push_commands(commands, Some(paint), None);
	}

	/// A line through `points`, broken wherever one is behind the player.
	fn polyline(&mut self, points: &[Option<(f64, f64)>], paint: Color, width: f64) {
		let mut commands = Vec::with_capacity(points.len());
		let mut drawing = false;
		for point in points {
			match point {
				Some((x, y)) => {
					let pt = Point::new(unit(*x), unit(*y));
					commands.push(if drawing {
						PathCommand::LineTo(pt)
					} else {
						PathCommand::MoveTo(pt)
					});
					drawing = true;
				}
				None => drawing = false,
			}
		}
		self.push_commands(commands, None, Some((paint, width)));
	}

	/// A line through `points` in `tint` at `alpha`, broken wherever one is
	/// behind the player.
	pub fn line_through(
		&mut self,
		points: &[Option<(f64, f64)>],
		tint: Rgb,
		alpha: f64,
		width: f64,
	) {
		self.polyline(points, colour(tint, alpha), width);
	}

	/// The drawing, filling its parent.
	pub fn into_view(self, width: f64, height: f64) -> Element {
		let Ok(view_box) = ViewBox::new(0.0, 0.0, width as f32, height as f32) else {
			return View();
		};
		Vector(view_box)
			.scaling(VectorScaling::Stretch)
			.paths(self.paths)
			.class("absolute inset-0 w-full h-full")
			.aria_hidden(true)
	}

	/// Adds `paths` over what is drawn so far.
	pub(crate) fn extend(&mut self, paths: impl IntoIterator<Item = VectorPath>) {
		self.paths.extend(paths);
	}

	pub fn is_empty(&self) -> bool {
		self.paths.is_empty()
	}

	/// The paths drawn so far, for a drawing of the caller's own.
	pub(crate) fn into_paths(self) -> Vec<VectorPath> {
		self.paths
	}
}

/// The frame a hunt or a rift is drawn in: the vigil page under it, which
/// the drawn room is printed on ([`super::room`]), unless the platform draws
/// its camera's picture behind the scene, which must show through.
pub fn frame_class(camera: bool) -> &'static str {
	if camera {
		"relative w-full h-screen overflow-hidden"
	} else {
		"relative w-full h-screen overflow-hidden bg-[#342f33]"
	}
}

/// How brightly the next light of a sigil shows at `seconds`: it breathes,
/// slowly, so that the eye finds it — or holds steady under reduced motion.
fn breath(seconds: f64) -> f64 {
	if crate::platform::reduced_motion() {
		1.0
	} else {
		0.75 + 0.25 * (seconds * 2.4).sin()
	}
}

/// The ink under everything drawn over a camera's picture, so a light mark
/// holds over a bright room.
const SHADOW: Rgb = Rgb(0x02, 0x02, 0x03);

/// How near straight behind a light may be before the edge arrow settles
/// on one side: within this, the shortest turn either way is so nearly the
/// same that the arrow always says right, rather than flickering across
/// ±180° when the phone shakes.
const BEHIND_SETTLE: f64 = 5.0 * PI / 180.0;

/// Where the next light is from the middle of the view, and what the reaper
/// should do about it. This is the one reading the arrow and the words
/// share, so the drawn light, the reticle and the guidance agree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NextLight {
	/// The ring rests on it and the view is still: it is filling.
	Hold,
	/// The ring rests on it, but the phone is turning too fast for it to
	/// fill.
	Slow,
	/// It is on screen, away from the ring.
	Aim,
	/// It is off the left edge.
	Left,
	/// It is off the right edge.
	Right,
	/// It is above the view.
	Up,
	/// It is below the view.
	Down,
}

impl NextLight {
	/// What to do about the next light of `trace`, as `lens` sees the room.
	pub fn of(lens: &Lens, trace: &SigilTrace) -> Self {
		if trace.is_closed() {
			return Self::Hold;
		}

		let target = trace.direction_of(trace.caught());

		if trace.rests_on(lens.pose.forward) {
			return if lens.pose.turn_speed <= HuntRules::SIGIL_STEADY_SPEED {
				Self::Hold
			} else {
				Self::Slow
			};
		}

		if lens
			.place(target)
			.is_some_and(|(x, y)| !off_screen(lens, x, y))
		{
			return Self::Aim;
		}

		let bearing = bearing(lens, target);
		let (across, up) = (bearing.cos(), bearing.sin());

		if across.abs() >= up.abs() {
			if across >= 0.0 {
				Self::Right
			} else {
				Self::Left
			}
		} else if up >= 0.0 {
			Self::Down
		} else {
			Self::Up
		}
	}
}

/// Which way on the screen `target` lies from the middle of the view, in
/// radians clockwise from the right edge: 0 is right, π/2 down, −π/2 up and
/// π or −π left.
///
/// It is read through the view's own right and up, so a rolled phone turns
/// the arrow with its picture. A light behind the player has no place on
/// the screen: its arrow names the shorter way round, and exactly behind
/// settles on the right (see [`BEHIND_SETTLE`]) rather than choosing by the
/// sign of a vanishing number.
pub(crate) fn bearing(lens: &Lens, target: Vec3) -> f64 {
	let aim = lens.pose;
	let target = target.normalized();
	let (across, up, ahead) = (
		target.dot(aim.right),
		target.dot(aim.up),
		target.dot(aim.forward),
	);

	if ahead > 0.0 {
		let half_height = (lens.fov / 2.0).tan();

		return (-up / ahead / half_height).atan2(across / ahead / (half_height * lens.aspect()));
	}

	// Keep the rear dead zone in the camera's frame too. World yaw can
	// call a clearly left-hand target "exactly behind" on a rolled phone.
	let side = across.atan2(-ahead);
	if side.abs() <= BEHIND_SETTLE {
		return 0.0;
	}

	if across >= 0.0 { 0.0 } else { PI }
}

/// The sigil hung in the room: its lights where they are around the player,
/// the thread drawn through those that have caught, the ring at the middle
/// that rests on them and fills as one catches, and which way to turn when
/// the next light is out of view.
pub fn sigil(sketch: &mut Sketch, lens: &Lens, trace: &SigilTrace, light: Rgb) {
	let count = trace.sigil.lights.len();
	let caught = trace.caught();
	let places: Vec<_> = (0..count)
		.map(|index| lens.place(trace.direction_of(index)))
		.collect();
	// The thread through what has caught, bent with the room: each stretch
	// is split so that it follows the sphere round the player.
	let mut thread = Vec::new();
	for index in 0..caught {
		let from = trace.direction_of(index);
		let to = if index + 1 < caught {
			trace.direction_of(index + 1)
		} else {
			lens.pose.forward
		};
		for step in 0..=8 {
			let t = f64::from(step) / 8.0;
			let between = (from * (1.0 - t) + to * t).normalized();
			thread.push(lens.place(between));
		}
		thread.push(None);
	}
	let fraying = trace.fraying();
	sketch.polyline(&thread, colour(SHADOW, 0.5), 4.0);
	sketch.polyline(&thread, colour(light, 0.85 * (1.0 - 0.6 * fraying)), 2.0);
	for (index, place) in places.iter().enumerate() {
		let Some(at) = *place else {
			continue;
		};
		match index.cmp(&caught) {
			std::cmp::Ordering::Less => {
				sketch.dot(at, 6.5, colour(SHADOW, 0.55));
				sketch.dot(at, 5.0, colour(light, 0.95));
			}
			std::cmp::Ordering::Equal => {
				let glow = breath(trace.seconds());
				sketch.dot(at, 22.0, colour(light, 0.12 * glow));
				sketch.ring(at, 15.0, colour(SHADOW, 0.6), 4.0);
				sketch.ring(at, 14.0, colour(light, glow), 2.0);
				sketch.dot(at, 5.0, colour(SHADOW, 0.75));
				sketch.dot(at, 4.0, colour(PAPER, glow));
			}
			std::cmp::Ordering::Greater => {
				sketch.ring(at, 9.0, colour(SHADOW, 0.45), 3.0);
				sketch.ring(at, 8.0, colour(light, 0.35), 1.0);
			}
		}
	}
	// The ring at the middle of the screen: what rests on a light. It has a
	// dark edge under it so it reads over a bright room, and its fill is an
	// arc rather than a colour alone.
	let centre = lens.centre();
	sketch.ring(centre, 26.0, colour(SHADOW, 0.55), 3.4);
	sketch.ring(centre, 26.0, colour(PAPER, 0.35), 1.0);
	sketch.arc(
		centre,
		27.0,
		-FRAC_PI_2,
		TAU * trace.fill(),
		colour(SHADOW, 0.6),
		4.2,
	);
	sketch.arc(
		centre,
		26.0,
		-FRAC_PI_2,
		TAU * trace.fill(),
		colour(light, 1.0),
		2.6,
	);
	sketch.dot(centre, 2.6, colour(SHADOW, 0.7));
	sketch.dot(centre, 1.8, colour(PAPER, 0.9));
	if caught < count && places[caught].is_none_or(|(x, y)| off_screen(lens, x, y)) {
		edge_pointer(
			sketch,
			lens,
			trace.direction_of(caught),
			light,
			breath(trace.seconds()),
		);
	}
}

fn off_screen(lens: &Lens, x: f64, y: f64) -> bool {
	x < 0.0 || y < 0.0 || x > lens.width || y > lens.height
}

/// An arrow at the edge of the screen toward `target`, out of view. Its
/// angle comes from the camera's own axes (see [`bearing`]), so it follows
/// the picture when the phone is rolled, and a light behind the player
/// always names a side.
fn edge_pointer(sketch: &mut Sketch, lens: &Lens, target: Vec3, light: Rgb, pulse: f64) {
	let angle = bearing(lens, target);
	let (cx, cy) = lens.centre();
	let (rx, ry) = (lens.width * 0.42, lens.height * 0.30);
	let tip = (cx + rx * angle.cos(), cy + ry * angle.sin());
	let back = |side: f64| {
		let spread = angle + PI + side * 0.45;
		(tip.0 + 18.0 * spread.cos(), tip.1 + 18.0 * spread.sin())
	};
	let points = [Some(back(1.0)), Some(tip), Some(back(-1.0))];

	sketch.polyline(&points, colour(SHADOW, 0.8 * pulse), 6.0);
	sketch.polyline(&points, colour(light, pulse), 3.0);
}

/// An open seal (art bible §10.3): its paper disc, its key ring inside, the
/// circle its spot hatch is clipped to, and how far apart the hatch is.
const SEAL_PAPER: f64 = 19.0;
const SEAL_RING: f64 = 13.5;
const SEAL_HATCH: f64 = 12.0;
const SEAL_HATCH_GAP: f64 = 2.6;

/// The level guide's ring, the HOLD ring's own size (§10.4), and
/// how far its spot plate drifts when the phone points straight up or down.
const LEVEL_RING: f64 = 64.0;
const LEVEL_DRIFT: f64 = 46.0;

/// What a player is shown while the phone is finding where it faces: a key
/// and paper ring at the middle of the view, and the same ring in the
/// reaper's `light`, out of register by how far the phone is from level. It
/// comes home as the phone does, whichever way that is.
pub fn level_guide(sketch: &mut Sketch, lens: &Lens, light: Rgb) {
	let (cx, cy) = lens.centre();
	// The ring lies toward the horizon: below the middle when the phone
	// points up, above it when it points down.
	let drift = (lens.pose.forward.y * LEVEL_DRIFT).round();
	sketch.ring((cx, cy), LEVEL_RING, colour(crate::ink::KEY, 1.0), 11.0);
	sketch.ring((cx, cy), LEVEL_RING, colour(crate::ink::PAPER, 1.0), 6.6);
	sketch.ring((cx, cy + drift), LEVEL_RING, colour(light, 1.0), 3.6);
	// A level mark at each side, where the ring comes home to.
	for side in [-1.0, 1.0] {
		let from = (cx + side * (LEVEL_RING + 9.0), cy);
		let to = (cx + side * (LEVEL_RING + 23.0), cy);
		sketch.line(from, to, colour(crate::ink::KEY, 1.0), 6.0);
		sketch.line(from, to, colour(crate::ink::PAPER, 1.0), 2.6);
	}
}

/// Which way the husk's place lies, at the edge of the screen, while the
/// light is not yet hung.
pub fn point_to(sketch: &mut Sketch, lens: &Lens, target: Vec3, light: Rgb) {
	if lens
		.place(target)
		.is_none_or(|(x, y)| off_screen(lens, x, y))
	{
		edge_pointer(sketch, lens, target, light, 1.0);
	}
}

/// Everything over a fight but the ring under the husk: the seals, the
/// shriek's edge, the orb's ring and the bruise of a blow. The orb itself is
/// in the world, with the reaper's arms, and the crosshair is printed with
/// the marks of their blows ([`crate::seams::viewmodel_marks`]), which step
/// it out the frame a blow lands. `show_order` numbers open seals in the
/// order they opened (the Weigher's perk).
pub fn fight(
	sketch: &mut Sketch,
	lens: &Lens,
	sim: &HuntSim,
	light: Rgb,
	wound: f64,
	show_order: bool,
	paused: bool,
) {
	let pose = sim.pose();
	// How the husk is seen from where the camera is, not from the hunt's
	// origin: the marks sit on what the player is shown.
	let way = pose.position - lens.eye;
	let seen = || lens.place_point(pose.position);
	let pulse = if crate::platform::reduced_motion() {
		1.0
	} else {
		0.55 + 0.45 * (sim.tick() as f64 / 9.0).sin()
	};
	let pointer = |sketch: &mut Sketch| {
		if seen().is_none_or(|(x, y)| off_screen(lens, x, y)) {
			edge_pointer(sketch, lens, way, light, pulse);
		}
	};
	match sim.phase() {
		HuntPhase::Stalk => {
			pointer(sketch);
			stalk_ring(sketch, lens, sim);
		}
		HuntPhase::Fight | HuntPhase::Windup | HuntPhase::Charge => {
			pointer(sketch);
			seals(sketch, lens, sim, light, show_order);
			if !paused {
				orb_ring(sketch, lens, sim);
			}
			if sim.phase() == HuntPhase::Charge
				&& let Some(at) = seen()
			{
				let radius = 30.0 + 140.0 * (1.0 - sim.charge_progress());
				sketch.ring(at, radius, colour(SHADOW, 0.45), 4.4);
				sketch.ring(at, radius, colour(WOUND, 0.4 + 0.4 * pulse), 2.0);
			}
		}
		HuntPhase::Shriek => {
			pointer(sketch);
			shriek_ring(sketch, lens, sim, light);
		}
		HuntPhase::Broken => {
			pointer(sketch);
			if !paused {
				orb_ring(sketch, lens, sim);
			}
		}
		HuntPhase::Capture | HuntPhase::Absorbed | HuntPhase::Escaped => {}
	}
	if matches!(sim.phase(), HuntPhase::Windup | HuntPhase::Shriek) {
		// The world goes dark around the husk: ink that closes in from the
		// edges. It swells and holds; it never flashes, and it is never red.
		let depth = if sim.phase() == HuntPhase::Shriek {
			1.0
		} else {
			sim.shriek_progress()
		};
		edge(sketch, lens, crate::ink::KEY, 90.0 * depth);
	}
	if wound > 0.0 {
		// A blow the reaper took: the edges bruise, and the bruise draws back.
		edge(sketch, lens, WOUND, 34.0 * wound);
	}
}

/// The ring that closes as the reaper steadies on an unaware husk, and frays
/// as the husk grows alarmed.
fn stalk_ring(sketch: &mut Sketch, lens: &Lens, sim: &HuntSim) {
	let steady = sim.steadiness();
	let alarm = sim.awareness();
	let eased = 1.0 - (1.0 - steady).powi(2);
	let radius = 40.0 - 18.0 * eased;
	let tint = crate::theme::PAPER.lerp(WOUND, alarm);
	let (cx, cy) = lens.centre();
	let jitter = if crate::platform::reduced_motion() {
		0.0
	} else {
		alarm * 3.0 * (sim.tick() as f64 * 1.7).sin()
	};
	let at = (cx + jitter, cy);
	sketch.ring(at, radius, colour(SHADOW, 0.55), 3.4);
	sketch.ring(at, radius, colour(tint, 0.35), 1.0);
	sketch.arc(
		at,
		radius,
		-FRAC_PI_2,
		TAU * steady,
		colour(SHADOW, 0.65),
		4.6,
	);
	sketch.arc(at, radius, -FRAC_PI_2, TAU * steady, colour(tint, 1.0), 2.4);
	sketch.dot((cx, cy), 2.8, colour(SHADOW, 0.65));
	sketch.dot((cx, cy), 1.6, colour(tint, 1.0));
}

/// A still ring that shows how much of the shriek hold is left.
fn shriek_ring(sketch: &mut Sketch, lens: &Lens, sim: &HuntSim, light: Rgb) {
	let centre = lens.centre();
	let sweep = TAU * (1.0 - sim.shriek_progress());
	sketch.ring(centre, 54.0, colour(SHADOW, 0.55), 3.6);
	sketch.ring(centre, 54.0, colour(PAPER, 0.25), 1.0);
	sketch.arc(centre, 54.0, -FRAC_PI_2, sweep, colour(SHADOW, 0.65), 5.4);
	sketch.arc(centre, 54.0, -FRAC_PI_2, sweep, colour(light, 0.95), 3.0);
}

/// Ink closing in from the edges of the view: tapering strokes in `tint`,
/// each pointing at the middle, as long as `width` at most. They are printed
/// opaque, so there is no grey frame over the room: what they cover is
/// covered, and what stands between them is seen.
fn edge(sketch: &mut Sketch, lens: &Lens, tint: Rgb, width: f64) {
	const STROKES: u32 = 64;
	let (cx, cy) = lens.centre();
	let mut random = SeededRandom::new(0xED6E);
	let mut commands = Vec::with_capacity(4 * STROKES as usize);
	let round = 2.0 * (lens.width + lens.height);
	let step = round / f64::from(STROKES);
	// A point on the edge, `along` it clockwise from the top left.
	let on_edge = |along: f64| {
		let along = along.rem_euclid(round);
		if along < lens.width {
			(along, 0.0)
		} else if along < lens.width + lens.height {
			(lens.width, along - lens.width)
		} else if along < 2.0 * lens.width + lens.height {
			(2.0 * lens.width + lens.height - along, lens.height)
		} else {
			(0.0, round - along)
		}
	};
	for stroke in 0..STROKES {
		let middle = step * (f64::from(stroke) + random.next_range(0.2, 0.8));
		let half = step * random.next_range(0.24, 0.46);
		let long = width * random.next_range(0.45, 1.0);
		let (x, y) = on_edge(middle);
		let away = (cx - x).hypot(cy - y);
		let tip = (x + (cx - x) / away * long, y + (cy - y) / away * long);
		for (index, (x, y)) in [on_edge(middle - half), tip, on_edge(middle + half)]
			.into_iter()
			.enumerate()
		{
			let at = Point::new(unit(x), unit(y));
			commands.push(if index == 0 {
				PathCommand::MoveTo(at)
			} else {
				PathCommand::LineTo(at)
			});
		}
		commands.push(PathCommand::Close);
	}
	sketch.push_commands(commands, Some(colour(tint, 1.0)), None);
}

/// The seals open on the husk: paper and key, with the reaper's light inside
/// them, so they read on any husk and in any room by shape alone (§10.3).
/// Nothing in them moves: they sit on a body that does.
fn seals(sketch: &mut Sketch, lens: &Lens, sim: &HuntSim, light: Rgb, show_order: bool) {
	let pose = sim.pose();
	for index in 0..sim.vessel().seals().len() {
		if !sim.seal_open(index) {
			continue;
		}
		let Some(at) = lens.place_point(pose.seal_position(index)) else {
			continue;
		};
		let rank = sim.seal_rank(index).unwrap_or(0);
		let key = colour(crate::ink::KEY, 1.0);
		let paper = colour(crate::ink::PAPER, 1.0);
		sketch.dot(at, SEAL_PAPER + 1.1, key);
		sketch.dot(at, SEAL_PAPER - 1.1, paper);
		sketch.push_commands(seal_hatch(at), None, Some((colour(light, 1.0), 1.7)));
		sketch.ring(at, SEAL_RING, key, 1.2);
		if show_order && rank == 0 {
			// The first to strike is filled: its middle is the sight's dot.
			sketch.dot(at, 4.2, key);
		}
		if show_order {
			// The order, as pips under the ring: one for the first to strike.
			let last = rank.min(4);
			let pip_at = |pip: usize| {
				(
					at.0 - 8.0 * last as f64 / 2.0 + 8.0 * pip as f64,
					at.1 + SEAL_PAPER + 8.0,
				)
			};
			sketch.dots((0..=last).map(pip_at), 3.8, key);
			sketch.dots((0..=last).map(pip_at), 2.4, paper);
		}
	}
}

/// A seal's hatch round `at`: lines at 60° clipped to its circle.
fn seal_hatch(at: (f64, f64)) -> Vec<PathCommand> {
	let (along, across) = ((0.5, -0.866), (0.866, 0.5));
	let lines = (SEAL_HATCH / SEAL_HATCH_GAP).floor() as i32;
	let mut commands = Vec::with_capacity(2 * (2 * lines as usize + 1));
	for line in -lines..=lines {
		let out = f64::from(line) * SEAL_HATCH_GAP;
		let half = (SEAL_HATCH * SEAL_HATCH - out * out).sqrt();
		let end = |side: f64| {
			Point::new(
				(at.0 + across.0 * out + along.0 * half * side) as f32,
				(at.1 + across.1 * out + along.1 * half * side) as f32,
			)
		};
		commands.push(PathCommand::MoveTo(end(-1.0)));
		commands.push(PathCommand::LineTo(end(1.0)));
	}
	commands
}

/// The colour of the ring under the husk, drawn strictly from Second Ink's
/// neutral and wound inks so nothing outside the palette or another class's
/// light is borrowed: Paper is open/weakened, Wound is danger (drawing breath
/// or charging), and Ash is stunned (differentiated by double-ring shape too).
pub(crate) const fn ring_colour(ring: HuskRing) -> Rgb {
	match ring {
		HuskRing::Open | HuskRing::Weakened => PAPER,
		HuskRing::DrawingBreath | HuskRing::Charging => WOUND,
		HuskRing::Stunned => crate::theme::ASH,
	}
}

/// The colour of an orb's ring and of an orb thrown, at `grade`.
fn orb_grade_colour(grade: reapers_rules::CaptureGrade) -> Rgb {
	match grade {
		reapers_rules::CaptureGrade::Plain => crate::theme::ASH,
		reapers_rules::CaptureGrade::Great => crate::theme::ASH.lerp(PAPER, 0.5),
		reapers_rules::CaptureGrade::Excellent => PAPER,
	}
}

/// The flattest the ring under a husk is drawn, as a share of how wide it
/// is: seen level with the floor it would be a line across the body.
const RING_FLATTEST: f64 = 0.22;

/// A leap on the room's grid shows where its feet come down as a ring on the
/// destination's own top, instead of a ring under a body already in the air.
/// It draws this wide at the gather and at touchdown, as a share of the
/// body's half width, and this faint and this far into the landing as it
/// settles.
const LANDING_WIDE: f64 = 1.0;
const LANDING_TIGHT: f64 = 0.55;
const LANDING_LINGER: f64 = 0.8;
const LANDING_ALPHA: f64 = 0.5;
/// How many points the projected landing ring is drawn through.
const LANDING_SEGMENTS: usize = 32;

/// The ring a grid leap shows on the top it is making for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LandingCue {
	/// The middle of the ring, on the surface the feet will reach.
	top: Vec3,
	/// How wide the ring is there, in metres.
	radius: f64,
	/// How strongly it is drawn, from 0 to 1.
	alpha: f64,
}

/// Where a leap on the room's grid will land, as the view can show it: a
/// faint ring on the actual top the feet reach, narrowing as the leap gets
/// there. Nothing is shown while gathering or in the air if the destination
/// is hidden floor or the room's own cover stands between it and the eye:
/// the cue is never a hint through something.
fn landing_cue(lens: &Lens, sim: &HuntSim) -> Option<LandingCue> {
	landing_cue_at(lens, &sim.pose(), sim.plan().room.as_ref())
}

fn landing_cue_at(lens: &Lens, pose: &HuskPose, room: Option<&RoomGrid>) -> Option<LandingCue> {
	let locomotion = pose.locomotion?;
	let fraction = locomotion.state_fraction.clamp(0.0, 1.0);
	let (top, approach, linger) = match locomotion.state {
		HuskMotionState::Crouch => {
			let landing = locomotion.next_foothold?;
			(destination_top(pose, landing), 0.5 * fraction, 1.0)
		}
		HuskMotionState::Air => {
			let landing = locomotion.next_foothold?;
			(destination_top(pose, landing), 0.5 + 0.5 * fraction, 1.0)
		}
		HuskMotionState::Land => {
			// Touchdown: the ring has arrived on the surface under the feet
			// and settles away over the first of the landing.
			let support = pose.ground?;
			(
				Vec3::new(pose.position.x, support, pose.position.z),
				1.0,
				1.0 - smooth(fraction / LANDING_LINGER),
			)
		}
		_ => return None,
	};
	if linger <= 0.02 || pose.footing == Footing::Hidden {
		return None;
	}
	if room.is_some_and(|grid| grid.hides_from(lens.eye, top - lens.eye)) {
		return None;
	}
	let radius =
		pose.half_width() * (LANDING_WIDE + (LANDING_TIGHT - LANDING_WIDE) * smooth(approach));
	Some(LandingCue {
		top,
		radius,
		alpha: LANDING_ALPHA * (0.35 + 0.65 * smooth(approach)) * linger,
	})
}

/// The top a landing reaches: the rules put the middle of the body where the
/// feet arrive, so the surface is half the body below it.
fn destination_top(pose: &HuskPose, landing: Vec3) -> Vec3 {
	Vec3::new(landing.x, landing.y - pose.half_height(), landing.z)
}

/// Draws the landing cue as a ring on the destination's own plane, every
/// point projected through the eye: a circle of the room, foreshortened as
/// the camera sees it, rather than an ellipse guessed from the body's width.
fn draw_landing_cue(sketch: &mut Sketch, lens: &Lens, cue: LandingCue, ring: HuskRing, beat: f64) {
	if cue.alpha <= 0.0 {
		return;
	}
	let alpha = cue.alpha * (0.75 + 0.25 * beat);
	let ring_at = |radius: f64| -> Vec<Option<(f64, f64)>> {
		(0..=LANDING_SEGMENTS)
			.map(|step| {
				let angle = TAU * step as f64 / LANDING_SEGMENTS as f64;
				lens.place_point(Vec3::new(
					cue.top.x + radius * angle.cos(),
					cue.top.y,
					cue.top.z + radius * angle.sin(),
				))
			})
			.collect()
	};
	let key = colour(crate::ink::KEY, alpha.min(0.8));
	let paint = colour(ring_colour(ring), alpha);
	sketch.polyline(&ring_at(cue.radius), key, 3.4);
	sketch.polyline(&ring_at(cue.radius), paint, 1.6);
	if ring != HuskRing::Open {
		// Any other state is told by a second ring as well as its colour.
		let outer = ring_at(cue.radius * 1.18);
		sketch.polyline(&outer, key, 2.4);
		sketch.polyline(&outer, paint, 1.0);
	}
}

/// The ring under a husk that says what it is about to do, lying flat under
/// its feet and open behind them, so it rings them and never crosses its
/// body. While it gathers or leaps on the room's grid, the ring is instead
/// shown on the top it is making for. It lies on the room's floor, so it is
/// drawn under the reaper's arms, unlike the rest of the fight's marks.
pub fn husk_ring(lens: &Lens, sim: &HuntSim) -> Element {
	let mut sketch = Sketch::default();
	draw_husk_ring(&mut sketch, lens, sim);
	sketch.into_view(lens.width, lens.height)
}

fn draw_husk_ring(sketch: &mut Sketch, lens: &Lens, sim: &HuntSim) {
	if matches!(
		sim.phase(),
		HuntPhase::Stalk | HuntPhase::Absorbed | HuntPhase::Escaped
	) {
		return;
	}
	let seconds = sim.tick() as f64 / HuntRules::TICK_RATE as f64;
	let pose = sim.pose();
	let ring = sim.ring();
	let beat = if crate::platform::reduced_motion() {
		1.0
	} else {
		0.5 + 0.5 * (seconds * if ring == HuskRing::Open { 3.0 } else { 8.0 }).sin()
	};
	if let Some(cue) = landing_cue(lens, sim) {
		draw_landing_cue(sketch, lens, cue, ring, beat);
		return;
	}
	let below = pose.position - Vec3::new(0.0, pose.half_height() * 0.95, 0.0);
	let across = below + lens.pose.right * pose.half_width() * 1.15;
	let (Some(at), Some(edge)) = (lens.place_point(below), lens.place_point(across)) else {
		return;
	};
	let wide = (edge.0 - at.0).hypot(edge.1 - at.1);
	let down = (below - lens.eye).normalized().y.abs();
	let flat = down.clamp(RING_FLATTEST, 1.0);
	let paint = colour(ring_colour(ring), 0.7 + 0.3 * beat);
	let width = if ring == HuskRing::Open { 2.0 } else { 3.2 };
	let key = colour(crate::ink::KEY, 1.0);
	sketch.round_it(at, (wide, wide * flat), key, width + 3.0);
	sketch.round_it(at, (wide, wide * flat), paint, width);
	if ring != HuskRing::Open {
		// Any other state rings it twice, so it is told by shape as well.
		let outer = (wide * 1.2, wide * 1.2 * flat);
		sketch.round_it(at, outer, key, 4.0);
		sketch.round_it(at, outer, paint, 1.6);
	}
}

/// What a press now would do, as the crosshair shows it. Each state has a
/// shape of its own, not only a colour, and the controls name the two that
/// need words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
	/// Not on the husk: a press does nothing to it.
	Off,
	/// On the husk, but too far for the blade or the class weapon.
	TooFar,
	/// A press now would strike the husk.
	On,
	/// A press now would strike an open seal, for twice the harm.
	Seal,
}

impl Sight {
	/// What the crosshair shows for `sim` along `aim`.
	pub fn of(sim: &HuntSim, aim: Vec3) -> Self {
		if sim.on_open_seal(aim) {
			return Self::Seal;
		}
		if sim.in_reach(aim) {
			return Self::On;
		}
		let stats = sim.stats();
		let reach = match reapers_rules::Arsenal::archetype_of(sim.selected_slot()) {
			Some(reapers_rules::Archetype::Blade) => stats.blade_reach_radians,
			Some(reapers_rules::Archetype::Heavy) => stats.heavy_reach_radians,
			_ => return Self::Off,
		};
		if sim.pose().covers(sim.eye().point(), aim, reach) {
			Self::TooFar
		} else {
			Self::Off
		}
	}
}

/// The crosshair at `centre`, the middle of the screen, where every weapon
/// and every orb goes: four open arms when a press would miss, arms closed
/// in when it would strike, a ring round them on an open seal, and a cross
/// when the husk is too far for the weapon in hand. Its arms stand `out`
/// further from the middle, as they do for an instant when a blow lands.
/// It says what a press would do by its shape, never by taking the husk's
/// colour (art bible §10.2): the seal's ring is key on a paper edge.
pub(crate) fn crosshair(sketch: &mut Sketch, centre: (f64, f64), sight: Sight, out: f64) {
	let (cx, cy) = centre;
	let (tint, alpha, width, gap) = match sight {
		Sight::Off => (PAPER, 0.75, 1.6, 7.0),
		Sight::TooFar => (crate::theme::ASH, 0.9, 1.8, 7.0),
		Sight::On => (PAPER, 1.0, 2.0, 4.0),
		Sight::Seal => (PAPER, 1.0, 2.4, 4.0),
	};
	let paint = colour(tint, alpha);
	// A dark edge under every stroke, so the crosshair reads over a bright
	// room as well as a dark one.
	let shadow = colour(SHADOW, 0.55);
	let arm = 9.0;
	// The four arms, as one path drawn twice: its dark edge, then its paint.
	// The cross of a husk too far meets in the middle; open arms stand off it.
	let (turn, near) = if sight == Sight::TooFar {
		(FRAC_PI_2 / 2.0, out)
	} else {
		(0.0, gap + out)
	};
	let mut arms = Vec::with_capacity(8);
	for side in 0..4 {
		let angle = turn + f64::from(side) * FRAC_PI_2;
		let (dx, dy) = (angle.cos(), angle.sin());
		for (reach, first) in [(near, true), (near + arm, false)] {
			let at = Point::new(unit(cx + dx * reach), unit(cy + dy * reach));
			arms.push(if first {
				PathCommand::MoveTo(at)
			} else {
				PathCommand::LineTo(at)
			});
		}
	}
	sketch.push_commands(arms.clone(), None, Some((shadow, width + 2.0)));
	sketch.push_commands(arms, None, Some((paint, width)));
	if sight == Sight::TooFar {
		return;
	}
	sketch.dot((cx, cy), 2.8, shadow);
	sketch.dot((cx, cy), 1.6, paint);
	if sight == Sight::Seal {
		let radius = gap + out + arm + 5.0;
		sketch.ring((cx, cy), radius, colour(crate::ink::PAPER, 1.0), 3.6);
		sketch.ring((cx, cy), radius, colour(crate::ink::KEY, 1.0), 1.6);
	}
}

/// While ORB is held: a ring that shrinks from the edge of the screen onto
/// the husk. Its thirds are drawn as faint guides, because where it is when
/// ORB is let go grades the throw.
fn orb_ring(sketch: &mut Sketch, lens: &Lens, sim: &HuntSim) {
	let Some(progress) = sim.orb_ring() else {
		return;
	};
	let pose = sim.pose();
	let husk = lens
		.place_point(pose.position)
		.unwrap_or_else(|| lens.centre());
	let (cx, cy) = husk;
	let distance = (pose.position - lens.eye).length().max(0.25);
	let tan_half = (lens.fov / 2.0).tan().max(0.05);
	let husk_radius = f64::max(
		24.0,
		pose.half_height() / distance / tan_half * lens.height / 2.0,
	);
	let outer = f64::min(lens.width, lens.height) * 0.48;
	let radius_at = |share: f64| outer - (outer - husk_radius) * share;
	let guide = colour(PAPER, 0.18);

	for third in [1.0 / 3.0, 2.0 / 3.0] {
		sketch.ring((cx, cy), radius_at(third), guide, 1.0);
	}
	sketch.ring((cx, cy), husk_radius, colour(PAPER, 0.32), 1.0);
	let grade = sim.orb_grade(lens.pose.forward);
	sketch.ring(
		(cx, cy),
		radius_at(progress),
		colour(SHADOW, 0.6),
		4.0 + 2.0 * grade.index() as f64,
	);
	sketch.ring(
		(cx, cy),
		radius_at(progress),
		colour(orb_grade_colour(grade), 1.0),
		2.0 + 2.0 * grade.index() as f64,
	);
}

#[cfg(test)]
mod tests {
	use reapers_rules::Difficulty;
	use reapers_rules::Gait;
	use reapers_rules::Rarity;
	use reapers_rules::Sigil;
	use reapers_rules::SigilLight;
	use reapers_rules::radians;

	use super::*;

	fn lens() -> Lens {
		Lens {
			width: 390.0,
			height: 844.0,
			pose: ArPose::AHEAD,
			fov: super::super::arena::HUNT_FOV,
			eye: Vec3::ZERO,
		}
	}

	/// A lens looking where `pose` says, at the hunt's default lens.
	fn looking(pose: ArPose) -> Lens {
		Lens { pose, ..lens() }
	}

	/// The crosshair for `sight`, its arms `out`: each path's colours, and
	/// how near the middle its nearest point comes.
	fn sight_paths(sight: Sight, out: f64) -> Vec<(Option<Color>, Option<Color>, f64)> {
		let centre = (195.0, 422.0);
		let mut sketch = Sketch::default();
		crosshair(&mut sketch, centre, sight, out);
		sketch
			.into_paths()
			.iter()
			.map(|path| {
				let nearest = path
					.data()
					.commands()
					.iter()
					.filter_map(|command| {
						match command {
							PathCommand::MoveTo(at) | PathCommand::LineTo(at) => Some(*at),
							PathCommand::CubicTo { to, .. } => Some(*to),
							_ => None,
						}
					})
					.map(|at| (f64::from(at.x) - centre.0).hypot(f64::from(at.y) - centre.1))
					.fold(f64::MAX, f64::min);
				(
					path.fill_color(),
					path.stroke_style().map(leptoskit::native::Stroke::color),
					nearest,
				)
			})
			.collect()
	}

	/// A blow steps the sight's arms out by as much as it says: the arms are
	/// its first two paths, their dark edge and their paint.
	#[test]
	fn a_blow_steps_the_sights_arms_out() {
		for sight in [Sight::Off, Sight::On, Sight::Seal] {
			let still = sight_paths(sight, 0.0);
			let stepped = sight_paths(sight, 3.0);
			for arm in 0..2 {
				let out = stepped[arm].2 - still[arm].2;
				assert!((out - 3.0).abs() < 0.6, "{sight:?}: {out} pt out");
			}
		}
	}

	/// An open seal is told by the ring's shape, key on a paper edge, and by
	/// nothing in the husk's colour: every stroke and fill is bone, key, paper
	/// or the dark edge under them all.
	#[test]
	fn the_sight_says_a_seal_by_shape_not_colour() {
		let key = colour(crate::ink::KEY, 1.0);
		let paper = colour(crate::ink::PAPER, 1.0);
		let paths = sight_paths(Sight::Seal, 0.0);
		let rings: Vec<Option<Color>> = paths
			.iter()
			.rev()
			.take(2)
			.map(|(_, stroke, _)| *stroke)
			.collect();
		assert_eq!(rings, [Some(key), Some(paper)], "key over a paper edge");
		let inks = [key, paper, colour(PAPER, 1.0), colour(SHADOW, 0.55)];
		for (fill, stroke, _) in paths {
			for paint in fill.into_iter().chain(stroke) {
				assert!(inks.contains(&paint), "{paint:?}");
			}
		}
	}

	/// A trace whose only light hangs along `direction`.
	fn trace_at(direction: Vec3) -> SigilTrace {
		let centre = direction.yaw();
		SigilTrace::new(
			Sigil {
				lights: vec![SigilLight {
					yaw: 0.0,
					pitch: direction.pitch(),
				}],
				radius: radians(6.0),
				hold_seconds: 0.6,
				fray_seconds: None,
			},
			centre,
		)
	}

	#[test]
	fn straight_ahead_is_the_middle_of_the_screen_and_behind_is_nowhere() {
		let lens = lens();
		let (x, y) = lens.place(Vec3::FORWARD).unwrap();
		assert!((x - 195.0).abs() < 1e-9 && (y - 422.0).abs() < 1e-9);
		assert_eq!(lens.place(Vec3::new(0.0, 0.0, -1.0)), None);
		let (right, _) = lens.place(Vec3::from_angles(0.2, 0.0)).unwrap();
		assert!(right > 195.0, "the hunt's yaw turns right");
		let (_, up) = lens.place(Vec3::from_angles(0.0, 0.2)).unwrap();
		assert!(up < 422.0, "and its pitch looks up");
	}

	#[test]
	fn a_moved_eye_sees_the_world_where_the_camera_shows_it() {
		// The player charted the room where they first stood, then moved
		// half a pace before the fight. The camera draws from where they
		// are, so the world's marks are placed from there — and pointing
		// the phone at a husk puts it under the crosshair, which the
		// direction from the origin (the rule the marks used to follow)
		// would miss by the width of the player's step on screen.
		let eye = Vec3::new(0.35, 0.05, -0.30);
		let husk = Vec3::new(0.0, -1.2, 2.4);
		let lens = Lens {
			pose: ArPose::looking((husk - eye).normalized(), 0.0),
			eye,
			..lens()
		};
		let (x, y) = lens.place_point(husk).unwrap();

		assert!((x - 195.0).abs() <= 1e-6 && (y - 422.0).abs() <= 1e-6);

		let (old_x, old_y) = lens.place(husk.normalized()).unwrap();
		let drift = (old_x - 195.0).hypot(old_y - 422.0);

		assert!(
			drift > 40.0,
			"the origin's direction is {drift} units from the middle, not far from it"
		);
	}

	#[test]
	fn guidance_turns_with_the_phones_roll_and_pitch() {
		for pose in [
			ArPose::AHEAD,
			ArPose {
				forward: Vec3::FORWARD,
				right: Vec3::UP,
				up: Vec3::new(-1.0, 0.0, 0.0),
				turn_speed: 0.0,
			},
			ArPose::looking(Vec3::from_angles(2.7, 1.2), 0.0),
		] {
			let lens = Lens { pose, ..lens() };
			for (right, up) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
				let target = (pose.forward * 0.2 + pose.right * right + pose.up * up).normalized();
				let angle = bearing(&lens, target);
				let (x, y) = lens.place(target).unwrap();
				assert!((angle.cos() * (x - lens.width / 2.0)) >= -1e-9);
				assert!((angle.sin() * (y - lens.height / 2.0)) >= -1e-9);
			}
			// A target behind the phone still gives a finite, correct side
			// to turn toward; perspective projection alone cannot do this.
			for right in [-0.3, 0.3] {
				let target = (pose.forward * -1.0 + pose.right * right).normalized();
				let angle = bearing(&lens, target);
				assert!(angle.is_finite());
				assert!(angle.cos() * right > 0.0);
			}
		}
	}

	#[test]
	fn each_guided_light_can_be_centred_and_caught_with_a_rolled_phone() {
		for seed in 0..24 {
			let mut trace = SigilTrace::new(
				Sigil::draw(
					seed,
					&Rarity::Rare.sigil(),
					Gait::Ground,
					Difficulty::default(),
				),
				2.8,
			);
			for index in 0..trace.sigil.lights.len() {
				let target = trace.direction_of(index);
				let mut pose = ArPose::looking(target, 0.0);
				// Roll a quarter turn after finding the target. Its light
				// remains under the reticle and the rules still catch it.
				(pose.right, pose.up) = (pose.up, pose.right * -1.0);
				let lens = Lens { pose, ..lens() };
				let (x, y) = lens.place(target).unwrap();
				assert!((x - lens.width / 2.0).abs() < 1e-6);
				assert!((y - lens.height / 2.0).abs() < 1e-6);
				for _ in 0..300 {
					trace.advance(pose.forward, pose.turn_speed, 1.0 / 30.0);
					if trace.caught() > index {
						break;
					}
				}
				assert!(trace.caught() > index, "seed {seed}, light {index}");
			}
			assert!(trace.is_closed(), "seed {seed}");
		}
	}

	#[test]
	fn a_still_view_draws_the_same_picture() {
		let trace = SigilTrace::new(
			Sigil::draw(
				5,
				&Rarity::Rare.sigil(),
				Gait::Ground,
				Difficulty::default(),
			),
			0.0,
		);
		let draw = || {
			let mut sketch = Sketch::default();
			sigil(&mut sketch, &lens(), &trace, PAPER);
			sketch.paths
		};
		assert_eq!(draw(), draw());
		assert_ne!(draw().len(), 0);
	}

	#[test]
	fn the_edge_arrow_is_read_through_the_camera_not_the_world() {
		let lens = lens();
		let right = bearing(&lens, Vec3::from_angles(0.5, 0.0));
		assert!(
			right.abs() < 1e-9,
			"a light to the right is at the right edge"
		);
		assert!(bearing(&lens, Vec3::from_angles(-0.5, 0.0)) < -3.0);
		let up = bearing(&lens, Vec3::from_angles(0.0, 0.6));
		assert!((up + FRAC_PI_2).abs() < 1e-9, "{up}");
		let down = bearing(&lens, Vec3::from_angles(0.0, -0.6));
		assert!((down - FRAC_PI_2).abs() < 1e-9, "{down}");

		// The phone rolled a quarter turn: the world's up is now the
		// screen's sideways, so a light along the view's own up is up.
		let rolled = looking(ArPose {
			forward: Vec3::FORWARD,
			up: Vec3::new(1.0, 0.0, 0.0),
			right: Vec3::new(0.0, -1.0, 0.0),
			turn_speed: 0.0,
		});
		let along_up = rolled.pose.forward * 0.4 + rolled.pose.up * 0.9;
		let angle = bearing(&rolled, along_up);
		assert!((angle + FRAC_PI_2).abs() < 1e-9, "{angle}");
		assert_eq!(NextLight::of(&rolled, &trace_at(along_up)), NextLight::Up);
	}

	#[test]
	fn a_light_out_of_view_names_a_side_and_behind_settles_on_one() {
		let lens = lens();
		let next = |direction| NextLight::of(&lens, &trace_at(direction));

		assert_eq!(next(Vec3::from_angles(0.5, 0.0)), NextLight::Right);
		assert_eq!(next(Vec3::from_angles(-0.5, 0.0)), NextLight::Left);
		assert_eq!(next(Vec3::from_angles(0.0, 0.6)), NextLight::Up);
		assert_eq!(next(Vec3::from_angles(0.0, -0.6)), NextLight::Down);

		// Behind: the side is the shorter turn. Exactly behind is settled
		// on the right, and so is the whole cone either side of ±180°, so
		// the arrow does not flicker when the phone shakes at the seam.
		assert_eq!(next(Vec3::from_angles(2.5, 0.0)), NextLight::Right);
		assert_eq!(next(Vec3::from_angles(-2.5, 0.0)), NextLight::Left);
		assert_eq!(next(Vec3::from_angles(PI, 0.0)), NextLight::Right);
		assert_eq!(next(Vec3::from_angles(-PI, 0.0)), NextLight::Right);
		assert_eq!(next(Vec3::from_angles(PI - 0.02, 0.0)), NextLight::Right);
		assert_eq!(next(Vec3::from_angles(-PI + 0.02, 0.0)), NextLight::Right);
	}

	#[test]
	fn the_light_the_ring_rests_on_is_held_and_fills() {
		let trace = SigilTrace::new(
			Sigil::draw(
				5,
				&Rarity::Common.sigil(),
				Gait::Ground,
				Difficulty::default(),
			),
			0.4,
		);
		let target = trace.direction_of(0);
		let at = looking(ArPose::looking(target, 0.0));
		let (x, y) = at.place(target).unwrap();
		assert!((x - at.width / 2.0).abs() < 1e-9);
		assert!((y - at.height / 2.0).abs() < 1e-9);
		assert_eq!(NextLight::of(&at, &trace), NextLight::Hold);

		// Turning too fast at the same light does not fill it, and the guide
		// says so rather than saying to hold.
		let hurried = looking(ArPose::looking(target, HuntRules::SIGIL_STEADY_SPEED * 2.0));
		assert_eq!(NextLight::of(&hurried, &trace), NextLight::Slow);
	}

	#[test]
	fn the_projection_edge_and_the_arrow_agree() {
		let lens = lens();
		let half_width = (lens.fov / 2.0).tan() * lens.aspect();
		let yaw = half_width.atan();
		let (x, _) = lens.place(Vec3::from_angles(yaw, 0.0)).unwrap();
		assert!((x - lens.width).abs() < 1e-6, "{x}");
		assert!(bearing(&lens, Vec3::from_angles(yaw, 0.0)).abs() < 1e-9);
	}

	/// A grid walker of `vessel` `state` `fraction` through it, making for
	/// `landing` as the rules place its middle.
	fn leaping(
		vessel: reapers_rules::Vessel,
		state: HuskMotionState,
		fraction: f64,
		landing: Vec3,
	) -> HuskPose {
		let profile = vessel.locomotion();
		HuskPose {
			scale: profile.body_height / (2.0 * vessel.half_height()),
			ground: Some(-1.45),
			leaping: true,
			locomotion: Some(reapers_rules::HuskLocomotion {
				state,
				state_fraction: fraction,
				support_height: -1.45,
				next_foothold: Some(landing),
			}),
			..HuskPose::new(vessel, Vec3::new(0.0, -1.0, 1.6), PI)
		}
	}

	#[test]
	fn a_grid_leap_shows_its_landing_on_the_destination_top_and_lets_it_settle() {
		let lens = lens();
		let vessel = reapers_rules::Vessel::Penguin;
		let half = vessel.locomotion().half_height();
		let landing = Vec3::new(0.3, -1.45 + half, 2.4);
		let gathering = landing_cue_at(
			&lens,
			&leaping(vessel, HuskMotionState::Crouch, 0.0, landing),
			None,
		)
		.expect("a gather shows where it will land");
		let arriving = landing_cue_at(
			&lens,
			&leaping(vessel, HuskMotionState::Air, 0.9, landing),
			None,
		)
		.expect("a leap shows its landing");
		assert!((gathering.top.x - 0.3).abs() < 1e-9);
		assert!(
			(gathering.top.y + 1.45).abs() < 1e-9,
			"the cue is on the top, not the flying middle: {}",
			gathering.top.y
		);
		assert!(
			arriving.radius < gathering.radius,
			"the cue does not settle as the feet arrive: {} then {}",
			gathering.radius,
			arriving.radius
		);
		assert!(
			arriving.alpha > gathering.alpha,
			"the cue does not gather itself: {} then {}",
			gathering.alpha,
			arriving.alpha
		);

		// A standing husk keeps its feet ring, and a hidden destination gets
		// no cue at all.
		let mut standing = leaping(vessel, HuskMotionState::Air, 0.5, landing);
		standing.locomotion = None;
		assert!(landing_cue_at(&lens, &standing, None).is_none());
		let mut hidden = leaping(vessel, HuskMotionState::Air, 0.5, landing);
		hidden.footing = Footing::Hidden;
		assert!(landing_cue_at(&lens, &hidden, None).is_none());

		// Touchdown: the ring is on the floor under the feet and settles
		// away through the landing.
		let mut touched = leaping(vessel, HuskMotionState::Land, 0.0, landing);
		touched.position.y -= 0.11;
		let settled = landing_cue_at(&lens, &touched, None).expect("the ring arrives");
		assert!((settled.top.y + 1.45).abs() < 1e-9);
		touched.locomotion = touched.locomotion.map(|mut locomotion| {
			locomotion.state_fraction = 1.0;
			locomotion
		});
		assert!(landing_cue_at(&lens, &touched, None).is_none());
	}

	#[test]
	fn the_landing_cue_is_never_a_hint_through_cover() {
		let width = 20_usize;
		let depth = 40_usize;
		let mut cells = vec![reapers_rules::RoomCell::walkable(0).byte(); width * depth];
		// A counter a metre ahead, tall enough to stand in the line from the
		// eye to a landing two metres away.
		cells[15 * width + 10] = reapers_rules::RoomCell::obstacle(120).byte();
		let grid = RoomGrid::new(145, 0, 0, 20, 40, 10, 5, vec![0], cells);
		let vessel = reapers_rules::Vessel::Penguin;
		let landing = Vec3::new(0.0, -1.45 + vessel.locomotion().half_height(), 2.0);
		let pose = leaping(vessel, HuskMotionState::Air, 0.7, landing);
		let top = destination_top(&pose, landing);
		assert!(
			grid.hides_from(Vec3::ZERO, top),
			"the cover does not stand in the way"
		);
		assert!(landing_cue_at(&lens(), &pose, Some(&grid)).is_none());
		assert!(
			landing_cue_at(&lens(), &pose, None).is_some(),
			"without the room there is nothing to hide behind"
		);
	}

	#[test]
	fn the_landing_cue_is_projected_from_the_camera_eye() {
		let eye = Vec3::new(0.45, 0.08, -0.35);
		let lens = Lens {
			eye,
			pose: ArPose::looking(Vec3::FORWARD, 0.0),
			..lens()
		};
		let vessel = reapers_rules::Vessel::Penguin;
		let landing = Vec3::new(0.0, -1.45 + vessel.locomotion().half_height(), 2.6);
		let cue = landing_cue_at(
			&lens,
			&leaping(vessel, HuskMotionState::Air, 0.5, landing),
			None,
		)
		.expect("a leap shows its landing");
		let mut sketch = Sketch::default();
		draw_landing_cue(&mut sketch, &lens, cue, HuskRing::Open, 1.0);
		let paths = sketch.into_paths();
		let first = paths[0]
			.data()
			.commands()
			.iter()
			.find_map(|command| {
				match command {
					PathCommand::MoveTo(at) | PathCommand::LineTo(at) => Some(*at),
					_ => None,
				}
			})
			.expect("the ring starts somewhere");
		let start = Vec3::new(cue.top.x + cue.radius, cue.top.y, cue.top.z);
		let (x, y) = lens.place_point(start).expect("the ring is in view");
		assert!(
			(f64::from(first.x) - x).abs() < 1.5 && (f64::from(first.y) - y).abs() < 1.5,
			"the ring is not where the eye sees it: {first:?} against ({x}, {y})"
		);
		let (from_origin, origin_y) = lens.place(start.normalized()).expect("in view");
		assert!(
			(from_origin - x).hypot(origin_y - y) > 10.0,
			"the ring was placed from the origin, not the eye"
		);
	}
}
