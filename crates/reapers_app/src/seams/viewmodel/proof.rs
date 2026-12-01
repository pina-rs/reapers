//! The contact sheets of the arms' motion: what the seam shows, tick by
//! tick, drawn by the real renderer with the marks printed over it, over a
//! husk on a flat ground. Written outside the repository; ignored so a
//! normal test run does not need a GPU:
//!
//! ```sh
//! REAPERS_ARMS_PROOF=/tmp/arms cargo test -p reapers_app --lib \
//!   arms_proof_sheets -- --ignored --nocapture
//! ```
//!
//! `REAPERS_ARMS_SHEET` draws one sheet alone, by its name.

use std::f64::consts::PI;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use leptoskit::native::vector::PathCommand;
use leptoskit::scene3d::Op;
use leptoskit::scene3d::client::Scene;
use leptoskit_3d::Asset;
use leptoskit_3d::Gpu;
use leptoskit_3d::Renderer;
use reapers_rules::HuskPose;
use reapers_rules::Nft;
use reapers_rules::NftCollection;
use reapers_rules::Vec3;

use super::*;
use crate::hunt::arms::STAB_CONTACT_TICKS;
use crate::render::arms::ViewAction;
use crate::render::husk::HuskMood;
use crate::render::husk::HuskRig;
use crate::render::juice::dive_zoom;
use crate::render::juice::zoomed_fov;
use crate::render::reaction::HuskPlight;
use crate::render::scene::light_hunt;

/// A phone held upright, as the art bible lays the hunt out.
const VIEW: (u32, u32) = (390, 844);
/// The part of the view a tile shows, and how many of its pixels each of a
/// tile's is: the arms never reach its top.
const TOP: u32 = 240;
const HALVED: u32 = 2;
/// The hunt's lens, and where the husk stands in it.
const FOV: f32 = 62.0 * std::f32::consts::PI / 180.0;
const HUSK_AT: [f32; 3] = [0.0, -0.5, -3.2];
/// A mid grey, between a dark room and a bright one.
const GROUND: [u8; 3] = [148, 144, 136];

/// Something the arms begin, on its tick, as the hunt would tell the seam.
#[derive(Clone, Copy)]
struct Cue {
	/// The tick it is told on, and the tick the action began.
	tick: i64,
	began: i64,
	action: ViewAction,
	/// Whether it lands a blow on the husk.
	lands: bool,
	rounds: i64,
}

const fn cue(tick: i64, action: ViewAction) -> Cue {
	Cue {
		tick,
		began: tick,
		action,
		lands: matches!(action, ViewAction::Stab { .. }),
		rounds: 0,
	}
}

/// One scene in the real renderer, drawn a tick at a time.
struct Painter {
	renderer: Renderer,
}

impl Painter {
	fn new(gpu: &Gpu) -> Self {
		Self {
			renderer: Renderer::new(gpu),
		}
	}

	fn step(&mut self, scene: &Scene) {
		let world = self.renderer.world_mut();
		world.apply(scene.take_ops());
		for (asset, path) in world.take_loads() {
			let file = format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"));
			let bytes = std::fs::read(&file).unwrap_or_else(|error| panic!("{file}: {error}"));
			world.asset_loaded(asset, Ok(Arc::new(Asset::from_slice(&bytes).unwrap())));
		}
		self.renderer.advance(1.0 / 60.0);
	}

	fn over(&mut self, picture: &mut [[u8; 3]]) {
		let pixels = self.renderer.render_to_rgba(VIEW.0, VIEW.1).unwrap();
		for (under, over) in picture.iter_mut().zip(pixels.as_chunks::<4>().0) {
			blend(
				under,
				[over[0], over[1], over[2]],
				f64::from(over[3]) / 255.0,
			);
		}
	}
}

fn blend(under: &mut [u8; 3], over: [u8; 3], alpha: f64) {
	for (under, over) in under.iter_mut().zip(over) {
		*under = (f64::from(*under) * (1.0 - alpha) + f64::from(over) * alpha).round() as u8;
	}
}

/// The loops `commands` draw, their curves cut into chords.
fn loops(commands: &[PathCommand]) -> Vec<(Vec<marks::At>, bool)> {
	let mut loops: Vec<(Vec<marks::At>, bool)> = Vec::new();
	let at = |point: leptoskit::native::vector::Point| (f64::from(point.x), f64::from(point.y));
	for command in commands {
		match *command {
			PathCommand::MoveTo(to) => loops.push((vec![at(to)], false)),
			PathCommand::LineTo(to) => loops.last_mut().unwrap().0.push(at(to)),
			PathCommand::QuadTo { control, to } => {
				let points = &mut loops.last_mut().unwrap().0;
				let (a, b, c) = (*points.last().unwrap(), at(control), at(to));
				points.extend((1..=8).map(|step| {
					let t = f64::from(step) / 8.0;
					let mix = |a: f64, b: f64, c: f64| {
						(1.0 - t).powi(2) * a + 2.0 * t * (1.0 - t) * b + t * t * c
					};
					(mix(a.0, b.0, c.0), mix(a.1, b.1, c.1))
				}));
			}
			PathCommand::CubicTo {
				control1,
				control2,
				to,
			} => {
				let points = &mut loops.last_mut().unwrap().0;
				let (from, by, then, end) =
					(*points.last().unwrap(), at(control1), at(control2), at(to));
				points.extend((1..=8).map(|step| {
					let t = f64::from(step) / 8.0;
					let left = 1.0 - t;
					let mix = |from: f64, by: f64, then: f64, end: f64| {
						left.powi(3) * from
							+ 3.0 * left * left * t * by
							+ 3.0 * left * t * t * then
							+ t.powi(3) * end
					};
					(
						mix(from.0, by.0, then.0, end.0),
						mix(from.1, by.1, then.1, end.1),
					)
				}));
			}
			PathCommand::Close => loops.last_mut().unwrap().1 = true,
		}
	}
	loops
}

/// Whether `at` is inside `loops`, wound either way.
fn inside(loops: &[(Vec<marks::At>, bool)], at: marks::At) -> bool {
	let mut winding = 0;
	for (points, _) in loops {
		for (index, &from) in points.iter().enumerate() {
			let to = points[(index + 1) % points.len()];
			let cross = (to.0 - from.0) * (at.1 - from.1) - (at.0 - from.0) * (to.1 - from.1);
			if from.1 <= at.1 && to.1 > at.1 && cross > 0.0 {
				winding += 1;
			} else if from.1 > at.1 && to.1 <= at.1 && cross < 0.0 {
				winding -= 1;
			}
		}
	}
	winding != 0
}

fn from_line(at: marks::At, from: marks::At, to: marks::At) -> f64 {
	let (dx, dy) = (to.0 - from.0, to.1 - from.1);
	let length = dx * dx + dy * dy;
	let along = if length > 0.0 {
		(((at.0 - from.0) * dx + (at.1 - from.1) * dy) / length).clamp(0.0, 1.0)
	} else {
		0.0
	};
	(at.0 - from.0 - dx * along).hypot(at.1 - from.1 - dy * along)
}

/// Prints `print`'s marks on `picture`.
fn mark(picture: &mut [[u8; 3]], print: &marks::Print) {
	const SAMPLES: [f64; 2] = [0.25, 0.75];
	for path in marks::sketch(print).into_paths() {
		let loops = loops(path.data().commands());
		let stroke = path
			.stroke_style()
			.map(|stroke| (f64::from(stroke.width()) / 2.0, stroke.color()));
		let half = stroke.map_or(0.0, |(half, _)| half) + 1.0;
		let points = || loops.iter().flat_map(|(points, _)| points.iter());
		let span = |pick: fn(&marks::At) -> f64, most: u32| {
			let low = points().map(pick).fold(f64::MAX, f64::min) - half;
			let high = points().map(pick).fold(f64::MIN, f64::max) + half;
			low.max(0.0) as u32..(high.max(0.0) as u32 + 1).min(most)
		};
		for y in span(|at| at.1, VIEW.1) {
			for x in span(|at| at.0, VIEW.0) {
				let samples = SAMPLES
					.iter()
					.flat_map(|dx| SAMPLES.map(|dy| (f64::from(x) + dx, f64::from(y) + dy)));
				let (mut filled, mut stroked) = (0.0, 0.0);
				for at in samples {
					if path.fill_color().is_some() && inside(&loops, at) {
						filled += 0.25;
					}
					if let Some((half, _)) = stroke
						&& loops.iter().any(|(points, closed)| {
							let count = points.len() - usize::from(!closed);
							(0..count).any(|index| {
								let to = points[(index + 1) % points.len()];
								from_line(at, points[index], to) <= half
							})
						}) {
						stroked += 0.25;
					}
				}
				let pixel = &mut picture[(y * VIEW.0 + x) as usize];
				if let Some(fill) = path.fill_color() {
					let alpha = filled * f64::from(fill.alpha()) / 255.0;
					blend(pixel, [fill.red(), fill.green(), fill.blue()], alpha);
				}
				if let Some((_, color)) = stroke {
					let alpha = stroked * f64::from(color.alpha()) / 255.0;
					blend(pixel, [color.red(), color.green(), color.blue()], alpha);
				}
			}
		}
	}
}

/// What the seam shows of `cues` on each of the ticks in `shown`, with the
/// slot of `archetype` in hand.
#[allow(
	clippy::too_many_lines,
	reason = "one frame of the seam, in its own order"
)]
fn play(gpu: &Gpu, archetype: Archetype, cues: &[Cue], shown: &[i64]) -> Vec<Vec<[u8; 3]>> {
	let arms_scene = Scene::new(SceneId(1));
	let world_scene = Scene::new(SceneId(2));
	let mut arms_painter = Painter::new(gpu);
	let mut world_painter = Painter::new(gpu);
	let mut rig = ViewmodelRig::spawn(&arms_scene, ink::LANTERN);
	light_hunt(&world_scene, false);
	let nft = Nft::new(NftCollection::DegenApes, 1);
	let mut husk = HuskRig::spawn(&world_scene, nft.collection.vessel(), &nft);
	husk.seen_by(&world_scene, ink::LANTERN);
	let at = HUSK_AT.map(f64::from);
	husk.place(&HuskPose::new(
		nft.collection.vessel(),
		Vec3::new(at[0], at[1], -at[2]),
		PI,
	));
	let seam = seam();
	let mut seam = seam.borrow_mut();
	seam.landed.clear();
	let mut trailing = arms::Trailing::default();
	let mut cut = None;
	let mut props = ViewmodelProps::at_rest(archetype, WeaponKind::Scythe, 0);
	props.action_tick = -60;
	props.sight = Some(Sight::On);
	let mut frames = Vec::new();
	for tick in 0..=*shown.last().unwrap() {
		// The seam hears a tick's events once it is past.
		for cue in cues.iter().filter(|cue| cue.tick + 1 == tick) {
			let mut next = props;
			next.action = cue.action;
			next.action_tick = cue.began;
			next.now = tick;
			next.counts.rounds = cue.rounds;
			if cue.lands {
				let landed = cue.tick + STAB_CONTACT_TICKS;
				next.juice.land(Jolt::Stab, landed);
				let spread = (cue.tick as f32 * 2.4).sin();
				next.hit = Some(HitView {
					tick: landed,
					at: [0.1 * spread, -0.14, HUSK_AT[2] + 0.32],
					damage: 9,
					crit: false,
					seal: false,
					cadence: 1,
					color: husk.light,
				});
			}
			cut = next_cut(&props, &next, cut);
			props = next;
		}
		props.now = tick;
		let shown_at = tick as f64;
		let since = props.action_seconds(shown_at);
		let clock = (props.juice.motion_tick(shown_at) / f64::from(TICKS_PER_SECOND)) as f32;
		let mut pose = arms::flowing(props.manner(), props.action, since, clock, cut, true);
		let untrailed = pose;
		let moved = (props.juice.motion_tick(shown_at) - props.juice.motion_tick(shown_at - 1.0))
			/ f64::from(TICKS_PER_SECOND);
		trailing.follow(&mut pose, [0.0; 2], 1.0 / 60.0, moved as f32, true);
		let zoom = dive_zoom(dive(props.action, since), -HUSK_AT[2]);
		let fov_y = zoomed_fov(FOV, zoom);
		let view = (f64::from(VIEW.0), f64::from(VIEW.1));
		let world = WorldView {
			scene: Key::Fixed("arms-proof"),
			camera: Transform {
				rotation: shake_turn(&props.juice, shown_at, fov_y, VIEW.1 as f32),
				..Transform::IDENTITY
			},
			fov_y,
			aspect: (view.0 / view.1) as f32,
			height: VIEW.1 as f32,
			husk: HUSK_AT,
			ground: [HUSK_AT[0], -1.45, HUSK_AT[2]],
		};
		props.world = Some(world);
		let shot = Shot {
			props: &props,
			since,
			clock,
			cut,
			lively: true,
		};
		let mut print = shot.print(&world, shown_at, &untrailed, &pose);
		seam.land(&props, &world, shown_at, &pose, print.view, true);
		seam.blows(&mut print, &props, &world, shown_at, true);
		rig.show(
			&arms_scene,
			archetype,
			&pose,
			props.counts,
			props.juice.shake_at(shown_at),
			1.0 / 60.0,
		);
		world_scene.push(Op::SetCamera {
			transform: world.camera,
			fov_y,
			near: 0.05,
			far: 60.0,
		});
		if tick == 0 {
			husk.animate(
				&world_scene,
				0.1,
				HuskMood::default(),
				HuskPlight::default(),
			);
		}
		arms_painter.step(&arms_scene);
		world_painter.step(&world_scene);
		if shown.contains(&tick) {
			let mut picture = vec![GROUND; (VIEW.0 * VIEW.1) as usize];
			world_painter.over(&mut picture);
			arms_painter.over(&mut picture);
			mark(&mut picture, &print);
			frames.push(picture);
		}
	}
	seam.landed.clear();
	frames
}

/// The digits of a tick's label, five rows of three bits each.
const DIGITS: [[u8; 5]; 10] = [
	[7, 5, 5, 5, 7],
	[2, 6, 2, 2, 7],
	[7, 1, 7, 4, 7],
	[7, 1, 3, 1, 7],
	[5, 5, 7, 1, 1],
	[7, 4, 7, 1, 7],
	[7, 4, 7, 5, 7],
	[7, 1, 1, 2, 2],
	[7, 5, 7, 5, 7],
	[7, 5, 7, 1, 7],
];

/// Writes `frames`, halved and labelled with their ticks counted from
/// `zero`, `columns` across.
fn sheet(path: &Path, frames: &[Vec<[u8; 3]>], ticks: &[i64], columns: u32) {
	let tile = (VIEW.0 / HALVED, (VIEW.1 - TOP) / HALVED);
	let rows = (frames.len() as u32).div_ceil(columns);
	let size = (tile.0 * columns, tile.1 * rows);
	let mut pixels = vec![[255_u8; 3]; (size.0 * size.1) as usize];
	for (index, (frame, tick)) in frames.iter().zip(ticks).enumerate() {
		let left = index as u32 % columns * tile.0;
		let top = index as u32 / columns * tile.1;
		for y in 0..tile.1 {
			for x in 0..tile.0 - 1 {
				let mut sum = [0_u32; 3];
				for dy in 0..HALVED {
					for dx in 0..HALVED {
						let from = (TOP + y * HALVED + dy) * VIEW.0 + x * HALVED + dx;
						for (sum, value) in sum.iter_mut().zip(frame[from as usize]) {
							*sum += u32::from(value);
						}
					}
				}
				pixels[((top + y) * size.0 + left + x) as usize] =
					sum.map(|sum| (sum / HALVED / HALVED) as u8);
			}
		}
		for (place, digit) in tick.to_string().bytes().enumerate() {
			let rows = DIGITS[usize::from(digit - b'0')];
			for (row, bits) in rows.iter().enumerate() {
				for column in 0..3 {
					if bits >> (2 - column) & 1 == 1 {
						for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
							let x = left + 4 + place as u32 * 8 + column * 2 + dx;
							let y = top + 4 + row as u32 * 2 + dy;
							pixels[(y * size.0 + x) as usize] = [0; 3];
						}
					}
				}
			}
		}
	}
	let file = std::fs::File::create(path).unwrap();
	let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
	encoder.set_color(png::ColorType::Rgb);
	encoder.set_depth(png::BitDepth::Eight);
	encoder
		.write_header()
		.unwrap()
		.write_image_data(pixels.as_flattened())
		.unwrap();
	eprintln!("wrote {}", path.display());
}

#[test]
#[ignore = "writes the arms' contact sheets; run with --ignored"]
fn arms_proof_sheets() {
	let gpu = match Gpu::headless() {
		Ok(gpu) => gpu,
		Err(error) if error.is_unavailable() => {
			eprintln!("skipping the proof sheets: {error}");
			return;
		}
		Err(error) => panic!("{error}"),
	};
	let dir = std::env::var("REAPERS_ARMS_PROOF").map_or_else(
		|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp/arms"),
		PathBuf::from,
	);
	std::fs::create_dir_all(&dir).unwrap();
	let only = std::env::var("REAPERS_ARMS_SHEET").ok();
	let every = |from: i64, to: i64, step: usize| (from..=to).step_by(step).collect::<Vec<_>>();
	let stab = |nth| ViewAction::Stab { nth, dived: true };
	let flurry = [
		cue(0, ViewAction::DiveIn),
		cue(13, stab(0)),
		cue(24, stab(1)),
		cue(34, stab(2)),
		cue(44, ViewAction::DiveOut),
	];
	// Four at a husk in arm's reach, the last one on its own.
	let close = [(0, 0), (11, 1), (22, 2), (50, 3)]
		.map(|(tick, nth)| cue(tick, ViewAction::Stab { nth, dived: false }));
	let reload = [cue(0, ViewAction::Reload)];
	let active = [
		reload[0],
		Cue {
			rounds: 6,
			..cue(54, ViewAction::ActiveReload)
		},
	];
	// The rules fill the drum as the reload ends; the arms play on.
	let finished = [
		reload[0],
		Cue {
			began: 0,
			rounds: 6,
			..cue(84, ViewAction::Reload)
		},
	];
	for (name, archetype, cues, ticks) in [
		(
			"stab_flurry",
			Archetype::Blade,
			&flurry[..],
			every(0, 63, 2),
		),
		(
			"stab_flurry_every_tick",
			Archetype::Blade,
			&flurry[..],
			every(10, 49, 1),
		),
		("stab_close", Archetype::Blade, &close[..], every(0, 79, 2)),
		("reload", Archetype::Gun, &finished[..], every(0, 93, 3)),
		(
			"reload_every_tick",
			Archetype::Gun,
			&finished[..],
			every(1, 88, 1),
		),
		(
			"active_reload",
			Archetype::Gun,
			&active[..],
			every(42, 81, 1),
		),
	] {
		if only.as_deref().is_some_and(|only| only != name) {
			continue;
		}
		let frames = play(&gpu, archetype, cues, &ticks);
		sheet(&dir.join(format!("{name}.png")), &frames, &ticks, 8);
	}
}
