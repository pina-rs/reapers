//! The depth bench (`REAPERS_DEPTH_PROBE`): what the platform's AR makes of
//! the room, where the Flutter bench showed what its depth model did. It
//! follows the platform as a hunt does and, once a second, casts the
//! hunt's grid of rays against the platform's depth, drawing each ray's
//! distance as a shade, nearest brightest, with how long the look took.

use std::cell::RefCell;
use std::rc::Rc;

use leptoskit::native::Live;
use leptoskit::prelude::*;

use crate::hunt::camera;
use crate::hunt::camera::Gate;
use crate::hunt::camera::Question;
use crate::hunt::pose::LivePose;
use crate::hunt::pose::Tracking;
use crate::hunt::xr::Shared;
use crate::hunt::xr::follow;
use crate::l10n::Messages;
use crate::l10n::use_l10n;
use crate::render::ticker;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::fitted_title;
use crate::ui::heading;
use crate::ui::kit::BackButton;
use crate::ui::kit::Primary;
use crate::ui::kit::Quiet;
use crate::ui::kit::Secondary;
use crate::ui::kit::StatRow;
use crate::ui::light;

/// The farthest distance drawn, in metres; anything farther is as dark.
const FAR: f64 = 5.0;

struct Bench {
	run: Option<Rc<RefCell<Run>>>,
	drawn: RwSignal<u64>,
	mounted: usize,
}

/// A single Start press owns its permission questions and XR session.
struct Run {
	camera: Gate,
	shared: Shared,
	drawn: RwSignal<u64>,
	tick: Option<u64>,
	seconds: f64,
}

impl Run {
	fn begin(&mut self) -> Option<camera::Query> {
		if self.camera.is_open() {
			follow(&self.shared);
			self.redraw();
			return None;
		}
		self.ask(Question::Check)
	}

	fn ask(&mut self, question: Question) -> Option<camera::Query> {
		let generation = self.camera.ask(question, camera::clock(self.seconds))?;
		self.redraw();
		Some(camera::Query {
			generation,
			question,
		})
	}

	fn answered(
		&mut self,
		generation: u64,
		access: Option<camera::Access>,
	) -> Option<camera::Query> {
		if self.camera.expire(camera::clock(self.seconds)) {
			self.redraw();
		}
		match self.camera.answer(generation, access) {
			camera::Answer::Stale => return None,
			camera::Answer::Request => return self.ask(Question::Request),
			camera::Answer::Settled => {}
		}
		if self.camera.is_open() {
			follow(&self.shared);
		}
		self.redraw();
		None
	}

	fn frame(&mut self, delta: f64) -> Option<camera::Query> {
		self.seconds += delta;
		if self.camera.is_open() {
			self.shared.live.borrow_mut().advance(delta);
			self.redraw();
			return None;
		}
		let seconds = camera::clock(self.seconds);
		if self.camera.expire(seconds) {
			self.redraw();
		}
		let question = self.camera.due(seconds, false)?;
		self.ask(question)
	}

	fn redraw(&self) {
		self.drawn.update(|drawn| *drawn = drawn.wrapping_add(1));
	}
}

impl Drop for Run {
	fn drop(&mut self) {
		self.shared.done.set(true);
		if let Some(tick) = self.tick {
			ticker::cancel(tick);
		}
	}
}

thread_local! {
	static BENCH: RefCell<Option<Rc<RefCell<Bench>>>> = const { RefCell::new(None) };
}

fn bench() -> Rc<RefCell<Bench>> {
	BENCH.with_borrow_mut(|bench| {
		bench
			.get_or_insert_with(|| {
				Rc::new(RefCell::new(Bench {
					run: None,
					drawn: crate::ui::lasting(|| RwSignal::new(0)),
					mounted: 0,
				}))
			})
			.clone()
	})
}

fn mount(bench: &Rc<RefCell<Bench>>) {
	bench.borrow_mut().mounted += 1;
	let unmount = send_wrapper::SendWrapper::new(Rc::downgrade(bench));
	leptoskit::reactive::owner::on_cleanup(move || {
		if let Some(bench) = unmount.take().upgrade() {
			let mut state = bench.borrow_mut();
			state.mounted = state.mounted.saturating_sub(1);
			if state.mounted == 0 {
				state.run = None;
			}
		}
	});
}

/// Check native permission before following XR. Browsers still start from
/// the original press so their motion APIs receive the gesture.
fn start(asks_camera: bool) {
	let bench = bench();
	let run = {
		let mut bench = bench.borrow_mut();
		if bench.mounted == 0 || bench.run.is_some() {
			return;
		}
		let shared = Shared::default();
		shared.probing.set(true);
		let run = Rc::new(RefCell::new(Run {
			camera: Gate::new(asks_camera),
			shared,
			drawn: bench.drawn,
			tick: None,
			seconds: 0.0,
		}));
		bench.run = Some(Rc::clone(&run));
		run
	};
	let query = run.borrow_mut().begin();
	let ticking = Rc::downgrade(&run);
	let tick = ticker::every_frame(move |delta| {
		let Some(run) = ticking.upgrade() else {
			return false;
		};
		let query = run.borrow_mut().frame(delta);
		camera::dispatch(&run, query, Run::answered);
		true
	});
	run.borrow_mut().tick = Some(tick);
	camera::dispatch(&run, query, Run::answered);
}

/// Drop the run so outstanding permission and Settings answers have no
/// bench to start. The idle bench can start again with a fresh OS check.
fn stop() {
	let bench = bench();
	let mut bench = bench.borrow_mut();
	bench.run = None;
	bench.drawn.update(|drawn| *drawn = drawn.wrapping_add(1));
}

fn ask_camera(question: Question) {
	if let Some(run) = bench().borrow().run.clone() {
		let query = run.borrow_mut().ask(question);
		camera::dispatch(&run, query, Run::answered);
	}
}

fn open_settings() {
	if let Some(run) = bench().borrow().run.clone() {
		camera::launch_settings(&run, |run, opened| {
			run.camera
				.settings_result(opened, camera::clock(run.seconds));
			run.redraw();
		});
	}
}

/// The bench.
pub fn page() -> Element {
	view(camera::asks())
}

fn view(asks_camera: bool) -> Element {
	let words = use_l10n();
	let bench = bench();
	mount(&bench);
	let state = bench.borrow();
	let _ = state.drawn.get();
	let run = state.run.as_ref().map(|run| run.borrow());
	let column = View()
		.class(format!(
			"w-full max-w-[{}px] self-center px-[{}px] pt-2 pb-12 gap-3",
			space::COLUMN_OUTER,
			space::MARGIN
		))
		.test_id("depth-probe")
		.child(BackButton::new().back_or_home())
		.child(fitted_title(
			words.probe_title(),
			crate::ui::kit::measure(),
			Step::S6,
			PAPER,
		))
		.child(aside(words.probe_intro()));
	let column = match run.as_deref() {
		Some(run) if run.camera.blocks() => column.child(camera_status(&*words, &run.camera)),
		run => readings(column, &*words, run, asks_camera),
	};
	View()
		.class(format!("flex-1 w-full h-full {}", class::VIGIL_BG))
		.child(
			ScrollView()
				.class("flex-1 w-full pt-safe pb-safe")
				.child(column),
		)
}

fn camera_status(words: &dyn Messages, gate: &Gate) -> Element {
	use camera::Stage;

	let stage = gate.stage();
	let spot = light();
	let title = match stage {
		Stage::Checking => words.camera_checking_title(),
		Stage::Asking => words.camera_asking_title(),
		Stage::Unavailable => words.camera_unavailable_title(),
		Stage::Denied => words.camera_denied_title(),
		Stage::Blocked => words.camera_blocked_title(),
		Stage::Waiting => words.camera_waiting_title(),
		Stage::Restricted => words.camera_restricted_title(),
		Stage::Closed | Stage::Open => return View(),
	};
	let mut panel = View()
		.class("w-full gap-3 pt-2")
		.test_id("probe-camera")
		.child(heading(2, title, Step::S5.size(), PAPER).aria_live(Live::Polite));
	let detail = match stage {
		Stage::Asking => Some(words.probe_camera_prompt()),
		Stage::Blocked | Stage::Waiting if gate.settings_failed() => {
			Some(words.camera_settings_failed())
		}
		Stage::Blocked | Stage::Waiting => Some(words.probe_camera_settings()),
		_ => None,
	};
	if let Some(detail) = detail {
		panel = panel.child(aside(detail));
	}
	if stage == Stage::Denied {
		panel = panel.child(
			Primary::new(words.camera_allow(), spot)
				.test_id("probe-camera-allow")
				.on_press(|| ask_camera(Question::Request)),
		);
	}
	if matches!(stage, Stage::Blocked | Stage::Waiting) {
		panel = panel.child(
			Primary::new(words.camera_settings(), spot)
				.test_id("probe-camera-settings")
				.on_press(open_settings),
		);
	}
	if matches!(stage, Stage::Blocked | Stage::Waiting | Stage::Unavailable) {
		panel = panel.child(
			Secondary::new(words.camera_check())
				.test_id("probe-camera-check")
				.on_press(|| ask_camera(Question::Status)),
		);
	}
	panel.child(
		Quiet::new(words.common_back())
			.test_id("probe-camera-back")
			.on_press(stop),
	)
}

#[allow(
	clippy::too_many_lines,
	reason = "one table of readings, read top to bottom"
)]
fn readings(
	column: Element,
	words: &dyn Messages,
	run: Option<&Run>,
	asks_camera: bool,
) -> Element {
	let idle = LivePose::default();
	let live = run.map(|run| run.shared.live.borrow());
	let live = live.as_deref().unwrap_or(&idle);
	let pose = live.pose();
	let tracking = match live.tracking() {
		Tracking::Drag => words.probe_track_drag(),
		Tracking::Turning => words.probe_track_turning(),
		Tracking::World => words.probe_track_world(),
	};
	let mut column = column
		.child(StatRow::new(words.probe_following(), tracking).view())
		.child(
			StatRow::new(
				words.probe_facing(),
				words.probe_facing_value(
					&format!("{:.0}", pose.forward.yaw().to_degrees()),
					&format!("{:.0}", pose.forward.pitch().to_degrees()),
					&format!("{:.1}", pose.turn_speed),
				),
			)
			.view(),
		)
		.child(
			StatRow::new(
				words.probe_lens(),
				live.fov.map_or_else(
					|| words.probe_lens_none().to_owned(),
					|fov| words.probe_lens_value(&format!("{:.1}", fov.to_degrees())),
				),
			)
			.view(),
		)
		.child(
			StatRow::new(
				words.probe_floor(),
				live.eye_height.map_or_else(
					|| words.probe_floor_none().to_owned(),
					|height| words.probe_floor_value(&format!("{height:.2}")),
				),
			)
			.view(),
		)
		.child(
			StatRow::new(
				words.probe_depth(),
				if live.depth {
					words.probe_depth_measured()
				} else {
					words.probe_depth_none()
				},
			)
			.view(),
		);
	if run.is_some() {
		column = column.child(
			Secondary::new(words.probe_stop())
				.test_id("probe-stop")
				.on_press(stop),
		);
	}
	let look = run.map(|run| run.shared.last_look.borrow());
	let look = look.as_deref().and_then(Option::as_ref);
	match look {
		Some(look) => {
			let hits = look
				.distances
				.iter()
				.filter(|distance| distance.is_some())
				.count();
			column = column
				.child(
					StatRow::new(
						words.probe_last_look(),
						words.probe_last_look_value(
							hits as i64,
							look.distances.len() as i64,
							look.millis,
						),
					)
					.view(),
				)
				.child(picture(words, look));
		}
		None => {
			column = column.child(aside(if run.is_some() {
				words.probe_waiting()
			} else {
				words.probe_idle()
			}));
		}
	}
	if run.is_none() {
		column = column.child(
			View().class("w-full pt-2").child(
				Primary::new(words.probe_start(), light())
					.test_id("probe-start")
					.on_press(move || start(asks_camera)),
			),
		);
	}
	column
}

/// The look as a picture: one cell for each ray, nearest brightest.
fn picture(words: &dyn crate::l10n::Messages, look: &crate::hunt::xr::Look) -> Element {
	let (columns, rows) = (look.columns as f32, look.rows as f32);
	let Ok(view_box) = ViewBox::new(0.0, 0.0, columns, rows) else {
		return View();
	};
	let mut drawing = Vector(view_box);
	for (index, distance) in look.distances.iter().enumerate() {
		let (column, row) = ((index % look.columns) as f32, (index / look.columns) as f32);
		let shade = distance.map_or(0, |metres| {
			(255.0 * (1.0 - (metres / FAR).clamp(0.0, 1.0))) as u8
		});
		if let Ok(cell) = PathData::rect(column, row, 1.0, 1.0) {
			drawing =
				drawing.path(VectorPath::new(cell).fill(Color::rgba(shade, shade, shade, 0xFF)));
		}
	}
	drawing
		.class(format!("w-full h-[{}px]", (360.0 * rows / columns) as u32))
		.accessibility_label(words.probe_rays_label(look.columns as i64, look.rows as i64))
}

#[cfg(test)]
mod tests {
	use leptoskit::reactive::owner::Owner;
	use leptoskit::reactive::owner::provide_context;
	use leptoskit_testing::Finder;
	use leptoskit_testing::WidgetTester;

	use super::*;
	use crate::app::RenderScope;
	use crate::config::BuildFlags;
	use crate::hunt::camera::Access;
	use crate::l10n::En;
	use crate::l10n::L10n;
	use crate::platform::MemoryPrefs;
	use crate::state::Books;
	use crate::state::Game;

	fn tester(asks_camera: bool) -> WidgetTester {
		let owner = Owner::new();
		let (game, l10n) = owner.with(|| {
			let game = Game::new(
				BuildFlags {
					depth_probe: true,
					..BuildFlags::default()
				},
				Rc::new(MemoryPrefs::new()),
			);
			game.books
				.set(Books::Open(reapers_rules::PlayerState::default()));
			provide_context(game);
			let l10n = L10n::new(&[]);
			l10n.provide();
			(game, l10n)
		});
		let scope = RenderScope::new(owner);
		WidgetTester::new(
			move || {
				scope.render(|| {
					l10n.provide();
					provide_context(game);
					if asks_camera {
						view(true)
					} else {
						crate::screens::home::page()
					}
				})
			},
			390.0,
			844.0,
		)
		.expect("the depth bench mounts")
	}

	#[test]
	fn the_normal_depth_bench_starts_and_stops_without_a_permission_question() {
		let mut tester = tester(false);
		assert!(tester.find(&Finder::test_id("depth-probe")).is_ok());
		assert!(tester.find(&Finder::text(En.probe_idle())).is_ok());

		tester.tap(&Finder::test_id("probe-start")).expect("Start");
		assert!(tester.find(&Finder::test_id("probe-camera")).is_err());
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_ok());
		let shared = bench()
			.borrow()
			.run
			.as_ref()
			.unwrap()
			.borrow()
			.shared
			.clone();

		tester.tap(&Finder::test_id("probe-stop")).expect("Stop");
		assert!(shared.done.get());
		assert!(tester.find(&Finder::text(En.probe_idle())).is_ok());
		assert!(tester.find(&Finder::test_id("probe-start")).is_ok());
	}

	#[test]
	fn a_granted_camera_starts_the_bench_from_the_status_check() {
		let mut tester = tester(true);
		camera::answer_next_inline(Question::Check, Some(Access::Granted));

		tester.tap(&Finder::test_id("probe-start")).expect("Start");

		assert!(tester.find(&Finder::test_id("probe-camera")).is_err());
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_ok());
	}

	#[test]
	fn a_first_request_can_be_denied_then_allowed_from_the_bench() {
		let mut tester = tester(true);
		camera::answer_next_inline(Question::Check, Some(Access::CanAsk));

		tester.tap(&Finder::test_id("probe-start")).expect("Start");
		assert!(tester.find(&Finder::text(En.probe_camera_prompt())).is_ok());
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_err());
		let run = bench().borrow().run.clone().expect("permission request");
		let generation = run.borrow().camera.asked();
		run.borrow_mut().answered(generation, Some(Access::CanAsk));
		tester.pump();

		assert!(tester.find(&Finder::text(En.camera_denied_title())).is_ok());
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_err());
		camera::answer_next_inline(Question::Request, Some(Access::Granted));
		tester
			.tap(&Finder::test_id("probe-camera-allow"))
			.expect("Allow");
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_ok());
	}

	#[test]
	fn blocked_camera_offers_settings_before_the_bench_starts() {
		let mut tester = tester(true);
		camera::answer_next_inline(Question::Check, Some(Access::CannotAsk));

		tester.tap(&Finder::test_id("probe-start")).expect("Start");
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_err());
		assert!(tester.find(&Finder::test_id("probe-camera-allow")).is_err());
		tester
			.tap(&Finder::test_id("probe-camera-settings"))
			.expect("Open Settings");
		crate::platform::run_until_stalled();
		tester.pump();
		assert!(
			tester
				.find(&Finder::text(En.camera_settings_failed()))
				.is_ok()
		);

		camera::answer_next_inline(Question::Status, Some(Access::Granted));
		tester
			.tap(&Finder::test_id("probe-camera-check"))
			.expect("Check again");
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_ok());
	}

	#[test]
	fn backing_out_of_a_camera_check_ignores_its_late_answer() {
		let mut tester = tester(true);
		tester.tap(&Finder::test_id("probe-start")).expect("Start");
		assert!(
			tester
				.find(&Finder::text(En.camera_checking_title()))
				.is_ok()
		);

		tester
			.tap(&Finder::test_id("probe-camera-back"))
			.expect("Back");
		crate::platform::run_until_stalled();
		tester.pump();
		assert!(tester.find(&Finder::text(En.probe_idle())).is_ok());
		assert!(tester.find(&Finder::test_id("probe-camera")).is_err());

		camera::answer_next_inline(Question::Check, Some(Access::Granted));
		tester
			.tap(&Finder::test_id("probe-start"))
			.expect("Start again");
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_ok());
	}

	#[test]
	fn returning_with_a_grant_from_settings_starts_the_bench() {
		let mut tester = tester(true);
		camera::answer_next_inline(Question::Check, Some(Access::CannotAsk));
		tester.tap(&Finder::test_id("probe-start")).expect("Start");
		let run = bench().borrow().run.clone().expect("blocked camera");
		run.borrow_mut().camera.settings_result(true, 0.0);
		tester.pump();
		assert!(
			tester
				.find(&Finder::text(En.camera_waiting_title()))
				.is_ok()
		);

		camera::answer_next_inline(Question::Poll, Some(Access::Granted));
		let query = run.borrow_mut().frame(1.0);
		camera::dispatch(&run, query, Run::answered);
		tester.pump();
		assert!(tester.find(&Finder::text(En.probe_waiting())).is_ok());
	}
}
