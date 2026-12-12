//! A seat in a rift: four reapers round one husk at a real place. The
//! Flutter `RiftScreen`, less the session, which the route holds.
//!
//! Each reaper fights the husk through their own phone, exactly as in a
//! lone hunt, in the same [`Arena`]. What the circle shares is the ward, the
//! moments it has to hold still, and whether enough of it cut in the end.
//! This reaper's own `HuntSim` runs in rift mode as a `RiftSeat`, which is
//! brought up to date from every frame, and its standing goes up as whole
//! reports.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use leptoskit::prelude::*;
use reapers_rules::ClassPerk;
use reapers_rules::EscapeCause;
use reapers_rules::HuntLoadout;
use reapers_rules::HuntRules;
use reapers_rules::HuntSim;
use reapers_rules::HuntStats;
use reapers_rules::RiftFrame;
use reapers_rules::RiftPhase;
use reapers_rules::RiftReport;
use reapers_rules::RiftRules;
use reapers_rules::RiftSeat;
use reapers_rules::RiftSite;
use reapers_world::RiftPlacer;

use crate::hunt::arena::Arena;
use crate::hunt::camera;
use crate::hunt::camera::Gate;
use crate::hunt::controller::Fight;
use crate::hunt::controller::HuntController;
use crate::hunt::hud::Banner;
use crate::hunt::hud::Telling;
use crate::hunt::hud::banner_for;
use crate::hunt::hud::knock_for;
use crate::hunt::hud::status;
use crate::hunt::hud::status_view;
use crate::hunt::overlay::Lens;
use crate::hunt::overlay::Sketch;
use crate::hunt::overlay::fight;
use crate::hunt::overlay::frame_class;
use crate::hunt::overlay::husk_ring;
use crate::hunt::pose::Tracking;
use crate::hunt::room::room;
use crate::hunt::xr::Shared;
use crate::hunt::xr::follow;
use crate::l10n::Messages;
use crate::l10n::use_l10n;
use crate::platform;
use crate::render::pointer::Gesture;
use crate::render::pointer::on_gesture;
use crate::render::scene::RIFT;
use crate::seams::RiftViewProps;
use crate::seams::viewmodel_marks;
use crate::seams::viewmodel_view;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::WOUND;
use crate::ui::body;
use crate::ui::label;
use crate::ui::light;

/// A reaper who joins a fight already under way plays at most this much of
/// it standing still, to fall into step with the circle.
const MAX_CATCH_UP_TICKS: i64 = 2 * HuntRules::TICK_RATE;
/// Ticks between one report of this reaper's standing and the next.
const REPORT_EVERY_TICKS: i64 = 15;
/// How long a banner stays.
const BANNER_SECONDS: f64 = 1.3;

fn words() -> &'static dyn Messages {
	crate::app::messages()
}

/// Everything a rift keeps between renders.
#[allow(
	clippy::struct_excessive_bools,
	reason = "each is one thing the seat has done"
)]
pub struct RiftState {
	pub site: RiftSite,
	audio: Option<crate::state::Game>,
	arena: Arena,
	shared: Shared,
	/// Who the reaper was on the way in: sealing the rift changes the
	/// player, and the fight must not change under them when it does.
	loadout: HuntLoadout,
	autoplay: bool,
	report: Arc<dyn Fn(RiftReport) + Send + Sync>,
	/// Where the rift stands for this reaper.
	placer: RiftPlacer,
	frame: Option<RiftFrame>,
	rested: bool,
	following: bool,
	/// The camera's permission, settled before the seat follows the phone.
	camera: Gate,
	/// The player pressed to stand ready and is still settling the camera.
	/// The choice starts tracking even if the circle has begun fighting.
	pending_ready: bool,
	last_report_tick: i64,
	last_report: Option<RiftReport>,
	reported_end: bool,
	banner: Option<(Banner, f64)>,
	seconds: f64,
	mounted: u32,
	ticking: bool,
	drawn: RwSignal<u64>,
	fingerprint: u64,
	size: (f64, f64),
}

thread_local! {
	static CURRENT: RefCell<Option<Rc<RefCell<RiftState>>>> = const { RefCell::new(None) };
}

/// Tears down any active rift view state so the next entry starts cleanly.
pub fn clear() {
	if let Some(rift) = CURRENT.with_borrow_mut(Option::take) {
		let mut state = rift.borrow_mut();
		state.retire();
		state.mounted = 0;
	}
}

fn current() -> Option<Rc<RefCell<RiftState>>> {
	CURRENT.with_borrow(Clone::clone)
}

fn with_rift(action: impl FnOnce(&mut RiftState)) {
	if let Some(rift) = current() {
		action(&mut rift.borrow_mut());
	}
}

fn with_rift_camera(
	rift: &Rc<RefCell<RiftState>>,
	action: impl FnOnce(&mut RiftState) -> Option<camera::Query>,
) {
	let query = action(&mut rift.borrow_mut());
	camera::dispatch(rift, query, RiftState::camera_answered);
}

fn camera_action(
	rift: &Rc<RefCell<RiftState>>,
	action: impl Fn(&Rc<RefCell<RiftState>>) + Send + Sync + 'static,
) -> impl Fn() + Send + Sync + 'static {
	let rift = send_wrapper::SendWrapper::new(Rc::downgrade(rift));
	move || {
		let Some(rift) = rift.upgrade() else {
			return;
		};

		if !rift.borrow().is_closed() {
			action(&rift);
		}
	}
}

/// Presses FIRE once for the rift on screen.
fn fire() {
	with_rift(|rift| {
		if let Some(controller) = rift.arena.controller.as_mut() {
			controller.press();
		}
	});
}

/// Toggles holding/releasing ORB for keyboard and assistive-technology activation.
fn toggle_orb() {
	if crate::render::pointer::consume_orb_pointer_click() {
		return;
	}
	platform::tap();
	with_rift(|rift| {
		if let Some(controller) = rift.arena.controller.as_mut() {
			let held = controller.orb_held();
			controller.hold_orb(!held);
		}
	});
}

/// Draws the weapon in `slot`.
fn select_slot(slot: usize) {
	platform::tap();
	with_rift(|rift| {
		if let Some(controller) = rift.arena.controller.as_mut() {
			controller.select(slot);
		}
	});
}

impl RiftState {
	fn new(props: &RiftViewProps, loadout: HuntLoadout) -> Self {
		let size = platform::viewport();
		let relics = props.site.relics();
		let first = relics[0];
		let audio = leptoskit::reactive::owner::use_context::<crate::state::Game>();
		// As the hunt's: the camera's picture behind it in the native apps.
		let mut arena = Arena::new(
			RIFT,
			props.site.vessel(),
			&first,
			size.0 / size.1,
			cfg!(feature = "native"),
		);
		arena.height = size.1;
		arena.spot = if audio.is_some() {
			light()
		} else {
			crate::ink::light(loadout.reaper_class)
		};
		let shared = Shared {
			environment: arena.environment.clone(),
			scene: Some(arena.scene.id().0),
			..Shared::default()
		};
		Self {
			site: props.site,
			audio,
			arena,
			shared,
			loadout,
			autoplay: props.autoplay,
			report: props.report.clone(),
			placer: RiftPlacer::new(),
			frame: None,
			rested: false,
			following: false,
			camera: Gate::new(camera::asks()),
			pending_ready: false,
			last_report_tick: -REPORT_EVERY_TICKS,
			last_report: None,
			reported_end: false,
			banner: None,
			seconds: 0.0,
			mounted: 0,
			ticking: false,
			drawn: crate::ui::lasting(|| RwSignal::new(0)),
			fingerprint: 0,
			size,
		}
	}

	/// Stops this rift for good: nothing an answer arrives for may start it,
	/// and the camera question it left in flight is dropped rather than
	/// answered later.
	fn retire(&mut self) {
		self.shared.done.set(true);
		self.camera.abandon();
	}

	fn phase(&self) -> Option<RiftPhase> {
		self.frame.as_ref().map(|frame| frame.phase)
	}

	fn is_closed(&self) -> bool {
		self.shared.done.get() || self.phase().is_some_and(RiftPhase::is_over)
	}

	fn shows_camera_panel(&self) -> bool {
		!self.is_closed() && self.pending_ready && self.camera.blocks()
	}

	/// Starts following the platform's pose: from a press, which browsers
	/// ask for.
	fn follow(&mut self) {
		if !self.following && !self.is_closed() {
			self.following = true;
			self.shared.camera_declined.set(self.camera.without());
			follow(&self.shared);
		}
	}

	/// The player presses to stand ready. The camera's permission is settled
	/// first, because a session that opens without its picture stays that way
	/// for the whole rift; readiness goes up once the phone is followed. The
	/// first look is the OS's own state, never its prompt: a camera the
	/// player already granted opens at once.
	fn ready(&mut self) -> Option<camera::Query> {
		if self.pending_ready || self.is_closed() || self.phase() != Some(RiftPhase::Gathering) {
			return None;
		}
		self.pending_ready = true;
		if self.following || self.autoplay || self.camera.is_open() {
			self.finish_camera_choice();
			return None;
		}
		self.ask_camera(camera::Question::Check)
	}

	/// Follows the phone after the player's choice. Only the gathering
	/// circle needs a readiness report.
	fn finish_camera_choice(&mut self) {
		if !std::mem::take(&mut self.pending_ready) {
			return;
		}

		self.follow();
		if self.phase() == Some(RiftPhase::Gathering) {
			(self.report)(RiftReport::readiness(true));
		}
	}

	/// Records the question for dispatch after releasing the rift's borrow.
	fn ask_camera(&mut self, question: camera::Question) -> Option<camera::Query> {
		let generation = self.camera.ask(question, camera::clock(self.seconds))?;
		self.drawn.update(|drawn| *drawn += 1);
		Some(camera::Query {
			generation,
			question,
		})
	}

	fn camera_answered(
		&mut self,
		asked: u64,
		answer: Option<camera::Access>,
	) -> Option<camera::Query> {
		if self.is_closed() {
			return None;
		}
		if self.camera.expire(camera::clock(self.seconds)) {
			self.drawn.update(|drawn| *drawn += 1);
		}
		match self.camera.answer(asked, answer) {
			camera::Answer::Stale => return None,
			camera::Answer::Request if self.phase() == Some(RiftPhase::Gathering) => {
				return self.ask_camera(camera::Question::Request);
			}
			camera::Answer::Request | camera::Answer::Settled => {}
		}
		if answer == Some(camera::Access::Granted)
			&& self.following
			&& self.shared.active.get()
			&& !self.shared.live.borrow().camera
			&& !self.camera.without()
		{
			self.shared.reopen_camera.set(true);
		}
		if self.camera.is_open() {
			self.finish_camera_choice();
		}
		self.drawn.update(|drawn| *drawn += 1);
		None
	}

	fn poll_camera(&mut self) -> Option<camera::Query> {
		if self.is_closed() {
			return None;
		}

		let seconds = camera::clock(self.seconds);
		if self.camera.expire(seconds) {
			self.drawn.update(|drawn| *drawn += 1);
		}
		if self.autoplay {
			return None;
		}
		let live_without_picture = {
			let live = self.shared.live.borrow();
			self.following && self.shared.active.get() && !live.camera
		};
		let question = self.camera.due(seconds, live_without_picture)?;
		self.ask_camera(question)
	}

	fn without_camera(&mut self) {
		if !self.shows_camera_panel() {
			return;
		}

		self.camera.without_camera();
		self.finish_camera_choice();
		self.drawn.update(|drawn| *drawn += 1);
	}

	/// Takes in the rift's latest frame.
	fn on_frame(&mut self, next: &RiftFrame) {
		if next.phase.is_over() && self.pending_ready {
			self.pending_ready = false;
			self.camera.abandon();
		}

		let pose = self.shared.live.borrow().pose();
		let fighting = matches!(next.phase, RiftPhase::Fight | RiftPhase::Reap);
		let engaged = self.arena.controller.is_some();
		if !engaged {
			// What the platform knows of north; the rotation sensor's
			// heading is not one, so without a compass the rift stands dead
			// ahead.
			let standing = self
				.placer
				.observe(next, pose.forward.yaw(), None, platform::now());
			if let Some(standing) = standing {
				(self.report)(RiftReport {
					standing: Some(standing),
					..RiftReport::readiness(next.you().is_some_and(|you| you.ready))
				});
			}
		}
		if fighting && !engaged {
			// Once the fight is on the husk stays where it was last seen:
			// moving it would turn the reaper's own blade away from it.
			if let Ok(mut seat) = RiftSeat::new(
				next.seed,
				self.site,
				next.ward_max,
				&self.loadout,
				self.placer.sighting,
			) {
				seat.catch_up(next.tick.min(MAX_CATCH_UP_TICKS));
				let controller = if self.autoplay {
					HuntController::autoplay(Fight::Rift(seat))
				} else {
					HuntController::new(Fight::Rift(seat))
				};
				self.arena.engage(controller, self.loadout.weapon.kind);
			}
		} else if !engaged && !self.rested {
			// Nothing is being fought yet, but the husk already stands where
			// it will be fought.
			if let Ok(stats) = HuntStats::derive(&self.loadout, 1.0) {
				self.rested = true;
				let sim = HuntSim::rift(
					next.seed,
					self.site.vessel(),
					1.0,
					&stats,
					self.placer.sighting,
				);
				self.arena.rest(sim.pose());
			}
		}
		if let Some(seat) = self
			.arena
			.controller
			.as_mut()
			.and_then(HuntController::seat_mut)
		{
			let counted = next.you().map_or(0.0, |you| you.dealt);
			seat.sync(next.ward, counted);
		}
		self.frame = Some(next.clone());
	}

	fn tick(&mut self, delta: f64) -> Option<camera::Query> {
		self.size = platform::viewport();
		self.arena.aspect = self.size.0 / self.size.1;
		self.arena.height = self.size.1;
		self.seconds += delta;
		let camera_query = self.poll_camera();
		let live_pose = {
			let mut live = self.shared.live.borrow_mut();
			live.advance(delta);
			live.pose()
		};
		if let Some(position) = self.shared.live.borrow().position {
			self.arena.anchor(position);
		}
		if self.arena.controller.is_none() {
			self.arena.idle(delta, live_pose);
		} else {
			if !crate::render::pointer::follows_fingers()
				&& let Some(controller) = self.arena.controller.as_mut()
				&& !controller.plays_itself()
			{
				let holding = self.shared.live.borrow().holding;

				controller.hold_orb(holding);
			}
			let events = self.arena.advance(delta, live_pose, None);
			if let Some(arms) = self.arena.viewmodel() {
				crate::seams::viewmodel_show(&arms);
			}
			if let (Some(game), Some(controller)) = (self.audio, self.arena.controller.as_ref()) {
				game.shape(crate::sound::hunt_mix(controller.sim()));
			}
			for (_, event) in &events {
				knock_for(event);
				if let Some(banner) = banner_for(words(), event) {
					self.banner = Some((banner, self.seconds));
				}
			}
			self.send_report();
		}
		if self
			.banner
			.as_ref()
			.is_some_and(|(_, since)| self.seconds - since > BANNER_SECONDS)
		{
			self.banner = None;
		}
		let fingerprint = self.fingerprint();
		if fingerprint != self.fingerprint {
			self.fingerprint = fingerprint;
			self.drawn.update(|drawn| *drawn += 1);
		}
		camera_query
	}

	/// Sends this seat's whole standing, every few ticks and once when its
	/// part is over: never a change, so a lost or repeated one miscounts
	/// nothing.
	fn send_report(&mut self) {
		let Some(controller) = &self.arena.controller else {
			return;
		};
		let Some(seat) = controller.seat() else {
			return;
		};
		let over = seat.sim.is_over();
		let due = seat.sim.tick() - self.last_report_tick >= REPORT_EVERY_TICKS || over;
		if !due || self.reported_end {
			return;
		}
		let report = seat.report();
		if !over && self.last_report.as_ref() == Some(&report) {
			self.last_report_tick = seat.sim.tick();
			return;
		}
		self.last_report_tick = seat.sim.tick();
		self.reported_end = over;
		self.last_report = Some(report.clone());
		(self.report)(report);
	}

	fn fingerprint(&self) -> u64 {
		use std::hash::Hash;
		use std::hash::Hasher;
		let mut hasher = std::collections::hash_map::DefaultHasher::new();
		let lens = self.lens();
		let pose = lens.pose;
		let quantum = |value: f64| (value * 500.0).round() as i64;
		let pct = |value: f64| (value * 200.0).round() as i32;
		(
			quantum(pose.forward.x),
			quantum(pose.forward.y),
			quantum(pose.forward.z),
			quantum(lens.fov),
		)
			.hash(&mut hasher);
		pct(self.arena.wound).hash(&mut hasher);
		if let Some(controller) = &self.arena.controller {
			let sim = controller.sim();
			let husk = sim.pose().position;
			std::mem::discriminant(&sim.phase()).hash(&mut hasher);
			controller.slot().hash(&mut hasher);
			sim.resolve().hash(&mut hasher);
			sim.rounds().hash(&mut hasher);
			sim.reloading().hash(&mut hasher);
			sim.staggered().hash(&mut hasher);
			sim.outcome().is_some().hash(&mut hasher);
			(sim.ward().round() as i64).hash(&mut hasher);
			(sim.soul().floor() as i64).hash(&mut hasher);
			sim.art_charges().hash(&mut hasher);
			sim.dive_charges().hash(&mut hasher);
			if sim.reloading() {
				pct(sim.reload_progress()).hash(&mut hasher);
			}
			if sim.phase() == reapers_rules::HuntPhase::Windup
				|| sim.phase() == reapers_rules::HuntPhase::Shriek
			{
				pct(sim.shriek_progress()).hash(&mut hasher);
			}
			(quantum(husk.x), quantum(husk.y), quantum(husk.z)).hash(&mut hasher);
		}
		// The camera's picture and its question change what is drawn while
		// the phone stands still: the picture replaces the drawn room, and each
		// step of the question is its own panel.
		self.shared.live.borrow().camera.hash(&mut hasher);
		std::mem::discriminant(&self.camera.stage()).hash(&mut hasher);
		self.banner
			.as_ref()
			.map(|(banner, _)| banner.text.as_str())
			.hash(&mut hasher);
		hasher.finish()
	}

	fn lens(&self) -> Lens {
		let live = self.shared.live.borrow();
		Lens {
			width: self.size.0,
			height: self.size.1,
			pose: self.arena.pose(live.pose()),
			fov: self.arena.view_fov(),
			eye: self.arena.eye(),
		}
	}

	fn gesture(&mut self, gesture: Gesture) {
		let per_unit = self.arena.fov / self.size.1 * 3.0;
		super::super::hunt::controls::steer(
			gesture,
			&mut self.shared.live.borrow_mut(),
			per_unit,
			self.arena.controller.as_mut(),
		);
	}
}

fn mount(rift: &Rc<RefCell<RiftState>>) {
	let mut state = rift.borrow_mut();
	state.mounted += 1;
	if !state.ticking {
		state.ticking = true;
		let ticking = Rc::downgrade(rift);
		crate::render::ticker::every_frame(move |delta| {
			let Some(rift) = ticking.upgrade() else {
				return false;
			};
			let mut state = rift.borrow_mut();
			if state.mounted == 0 || state.shared.done.get() {
				state.ticking = false;
				state.retire();
				return false;
			}
			let query = state.tick(delta);
			drop(state);
			camera::dispatch(&rift, query, RiftState::camera_answered);
			true
		});
		let listener = Rc::downgrade(rift);
		on_gesture(state.arena.scene.id(), move |gesture| {
			if let Some(rift) = listener.upgrade() {
				rift.borrow_mut().gesture(gesture);
			}
		});
	}
	drop(state);
	let unmount = send_wrapper::SendWrapper::new(Rc::downgrade(rift));
	leptoskit::reactive::owner::on_cleanup(move || {
		if let Some(rift) = unmount.take().upgrade() {
			let mut rift = rift.borrow_mut();
			rift.mounted = rift.mounted.saturating_sub(1);
		}
	});
}

fn rift_for(props: &RiftViewProps) -> Rc<RefCell<RiftState>> {
	if let Some(rift) = current() {
		let same = {
			let state = rift.borrow();
			let same_session = match (&state.frame, &props.frame) {
				(Some(seen), Some(next)) => seen.seed == next.seed,
				(Some(seen), None) => !seen.phase.is_over(),
				(None, _) => true,
			};
			state.site == props.site && same_session && !state.shared.done.get()
		};
		if same {
			rift.borrow_mut().report = props.report.clone();
			return rift;
		}
		rift.borrow_mut().retire();
	}
	let loadout = leptoskit::reactive::owner::use_context::<crate::state::Game>()
		.and_then(|game| game.player())
		.map_or(HuntLoadout::BORROWED, |player| player.loadout());
	let rift = Rc::new(RefCell::new(RiftState::new(props, loadout)));
	CURRENT.with_borrow_mut(|current| *current = Some(rift.clone()));
	rift
}

/// The thumbs' controls for the circle's fight: the pistol and the art
/// alone, and nothing to teach.
fn thumbs(
	words: &dyn crate::l10n::Messages,
	state: &RiftState,
	controller: &HuntController,
	live: &crate::hunt::pose::LivePose,
) -> Element {
	let thumbs = super::super::hunt::controls::Thumbs {
		sim: controller.sim(),
		slot: controller.slot(),
		carried: std::array::from_fn(|slot| controller.carries(slot)),
		weapon: state.loadout.weapon.kind,
		spot: state.arena.spot,
		aim: state.arena.pose(live.pose()).forward,
		touchable: !controller.plays_itself(),
		orb_held: controller.orb_held(),
		on_fire: fire,
		on_orb: toggle_orb,
		on_slot: select_slot,
	};
	super::super::hunt::controls::controls(words, &thumbs)
}

/// The rift: the circle gathering over the husk at rest, the fight in the
/// same arena as a hunt with the circle under the ward, and how it ended.
#[allow(clippy::too_many_lines, reason = "one view, read top to bottom")]
pub fn rift_view(props: &RiftViewProps) -> Element {
	let rift = rift_for(props);
	mount(&rift);
	{
		let mut state = rift.borrow_mut();
		let fresh = match (&props.frame, &state.frame) {
			(Some(next), Some(seen)) => {
				next.tick != seen.tick
					|| next.phase != seen.phase
					|| next.ward.to_bits() != seen.ward.to_bits()
			}
			(Some(_), None) => true,
			_ => false,
		};
		if fresh && let Some(next) = &props.frame {
			state.on_frame(next);
		}
		if state.autoplay && state.arena.controller.is_none() {
			state.follow();
		}
	}
	let state = rift.borrow();
	let _ = state.drawn.get();
	let words = use_l10n();
	let lens = state.lens();
	// Where the platform draws its camera's picture behind the scene, the
	// room shows through: none is drawn, and nothing opaque under the scene.
	let camera = state.shared.live.borrow().camera;
	let mut sketch = Sketch::default();
	if !camera {
		room(&mut sketch, &lens);
	}
	let mut root = View()
		.class(frame_class(camera))
		.test_id("rift-view")
		.child(sketch.into_view(state.size.0, state.size.1))
		.child(
			Scene3d(state.arena.scene.id())
				.class("absolute inset-0 w-full h-full")
				.aria_hidden(true),
		);
	let over = props
		.frame
		.as_ref()
		.is_some_and(|frame| frame.phase.is_over());
	match (&state.arena.controller, &props.frame) {
		(Some(controller), Some(frame)) if !over => {
			let arms = state.arena.viewmodel();
			root = root.child(husk_ring(&lens, controller.sim()));
			if let Some(arms) = &arms {
				root = root.child(viewmodel_view(arms));
			}
			root = root.child(fight_marks(&state, &lens, controller.sim()));
			if arms.is_some() {
				// The marks of the reaper's blows, printed over the room's.
				root = root.child(viewmodel_marks());
			}
			let live = state.shared.live.borrow();
			let afterword = match controller.sim().outcome() {
				Some(outcome) if outcome.grade().is_some() => words.rift_cut_made(),
				Some(outcome) if outcome.escape() == Some(EscapeCause::Resolve) => {
					words.rift_cast_out()
				}
				Some(outcome) if outcome.escape() == Some(EscapeCause::Lapsed) => {
					words.rift_cut_missed()
				}
				_ => "",
			};
			let pose = state.arena.pose(live.pose());
			let shown = status(
				&*words,
				props.site.title(),
				controller.sim(),
				&Telling {
					turn_speed: pose.turn_speed,
					follows_device: live.tracking() != Tracking::Drag,
					aim: pose.forward,
					banner: state.banner.as_ref().map(|(banner, _)| banner.clone()),
					lesson: None,
					pause: None,
					afterword,
				},
			);
			let controls = thumbs(&*words, &state, controller, &live);
			let leave = props.on_leave.clone();
			root = root.child(
				View()
					.class("absolute inset-0")
					.child(status_view(
						&*words,
						&shown,
						Some(circle(&*words, frame)),
						Some(Box::new(move || leave())),
					))
					.child(controls),
			);
		}
		_ => {
			root = root.child(lobby(props, &state, &rift));
		}
	}
	if state.shows_camera_panel() {
		let leave = props.on_leave.clone();
		root = root.child(camera::panel(
			&*words,
			&state.camera,
			"rift",
			&camera::Actions::new(
				camera_action(&rift, |rift| {
					camera_question(rift, camera::Question::Request);
				}),
				camera_action(&rift, camera_settings),
				camera_action(&rift, |rift| {
					camera_question(rift, camera::Question::Status);
				}),
				camera_action(&rift, |rift| rift.borrow_mut().without_camera()),
				camera_action(&rift, move |rift| {
					if rift.borrow().shows_camera_panel() {
						leave();
					}
				}),
			),
		));
	}

	root
}

fn camera_question(rift: &Rc<RefCell<RiftState>>, question: camera::Question) {
	with_rift_camera(rift, |state| {
		if state.shows_camera_panel() {
			state.ask_camera(question)
		} else {
			None
		}
	});
}

fn camera_settings(rift: &Rc<RefCell<RiftState>>) {
	if !matches!(
		rift.borrow().camera.stage(),
		camera::Stage::Blocked | camera::Stage::Waiting
	) {
		return;
	}

	camera::launch_settings(rift, |state, opened| {
		if state.shows_camera_panel() {
			state
				.camera
				.settings_result(opened, camera::clock(state.seconds));
			state.drawn.update(|drawn| *drawn += 1);
		}
	});
}

/// The room's marks and the fight's over it, seen through `lens`, for the
/// hunt `sim`.
fn fight_marks(state: &RiftState, lens: &Lens, sim: &HuntSim) -> Element {
	let mut marks = state
		.arena
		.room_marks(lens, state.shared.live.borrow().position);
	fight(
		&mut marks,
		lens,
		sim,
		state.arena.spot,
		state.arena.wound,
		state.loadout.reaper_class.perk() == ClassPerk::Measure,
		false,
	);
	marks.into_view(state.size.0, state.size.1)
}

/// One circle member's Second Ink meter bar on paper (hatched key normally,
/// solid key when cut, hatched wound when cast out).
fn circle_bar(share: f64, standing: bool, cut: bool, seed: u32) -> Element {
	use crate::ui::ink::Mark;
	use crate::ui::ink::Plate;
	use crate::ui::ink::Recipe;

	let mut bar = Plate::new(64.0, 8.0).flood(1.0, 1.0, 62.0, 6.0, PAPER);
	let fill_w = (share as f32 * 60.0).round();
	if fill_w > 0.5 {
		let poly = [
			(2.0, 2.0),
			(2.0 + fill_w, 2.0),
			(2.0 + fill_w, 6.0),
			(2.0, 6.0),
		];
		if !standing {
			bar = bar.stroke(
				&Recipe::once(Mark::hatch(&poly, 4.0, 60), seed.wrapping_add(1)),
				WOUND,
				1.3,
			);
		} else if cut {
			bar = bar.flood(2.0, 2.0, fill_w, 4.0, KEY);
		} else {
			bar = bar.stroke(
				&Recipe::once(Mark::hatch(&poly, 4.0, 60), seed.wrapping_add(1)),
				KEY,
				1.3,
			);
		}
	}
	bar = bar.stroke(
		&Recipe::once(Mark::rect(1.0, 1.0, 62.0, 6.0, 0.5), seed),
		if standing { KEY } else { WOUND },
		crate::theme::stroke::METER,
	);
	View()
		.class("relative w-full h-[8px]")
		.aria_hidden(true)
		.child(bar.over())
}

/// The circle during the fight, printed on a flat Second Ink paper slip
/// (hand-drawn key/wound meter plates, zero CSS borders, zero spot on paper,
/// ≥ 12 pt hunt floor, non-colour fallen/cut badges): who is in it, how much
/// of the ward each has taken, and who has made their cut.
fn circle(words: &dyn Messages, frame: &RiftFrame) -> Element {
	let fair_share = frame.ward_max / RiftRules::CIRCLE as f64;
	let mut row = View().class("w-full flex-row gap-3");
	for (index, member) in frame.members.iter().enumerate() {
		let you = index as i64 == frame.seat;
		let name = if you {
			words.rift_seat_you().to_owned()
		} else {
			member.name.clone()
		};
		let (name_ink, badge) = if !member.standing {
			(WOUND, Some(words.rift_member_cast_out()))
		} else if member.cut.is_some() {
			(KEY, Some(words.rift_member_cut()))
		} else if you {
			(KEY, None)
		} else {
			(crate::theme::RAISED, None)
		};
		let share = if member.cut.is_some() {
			1.0
		} else if fair_share > 0.0 {
			(member.dealt / fair_share).clamp(0.0, 1.0)
		} else {
			0.0
		};
		let seed = crate::theme::seed_for("rift-circle-bar").wrapping_add(index as u32 * 17);
		let mut cell = View()
			.class("flex-1 min-w-0 gap-1")
			.role(leptoskit::native::Role::Group)
			.accessibility_label(format!(
				"{name}, {:.0}%{}",
				share * 100.0,
				badge.map_or(String::new(), |b| format!(", {b}"))
			))
			.child(
				label(&name, Step::S2.size(), name_ink)
					.class("truncate")
					.aria_hidden(true),
			)
			.child(circle_bar(
				share,
				member.standing,
				member.cut.is_some(),
				seed,
			));
		if let Some(badge) = badge {
			cell = cell.child(
				label(badge, Step::S2.size(), name_ink)
					.class("truncate")
					.aria_hidden(true),
			);
		}
		row = row.child(cell);
	}
	let mut column = crate::hunt::hud::paper_slip("rift-circle")
		.class("w-full px-3 py-2 gap-2")
		.child(row);
	if frame.phase == RiftPhase::Reap {
		column = column.child(label(
			&words.rift_cuts(frame.cuts() as i64, frame.cuts_needed() as i64),
			Step::S2.size(),
			KEY,
		));
	}
	column
}

/// Before the fight, and after it: opaque vigil page with `BackButton`,
/// ready count during gathering, kit meter, wound-marked failure, and a
/// pinned Primary CTA.
#[allow(clippy::too_many_lines, reason = "one ledger, read top to bottom")]
fn lobby(props: &RiftViewProps, state: &RiftState, rift: &Rc<RefCell<RiftState>>) -> Element {
	let words = use_l10n();
	let spot = light();
	let leave_top = props.on_leave.clone();
	let leave_bottom = props.on_leave.clone();
	let mut column = View()
		.class(format!(
			"w-full max-w-[{}px] self-center px-[{}px] pt-safe-offset-2 pb-6 gap-3",
			crate::theme::space::COLUMN_OUTER,
			crate::theme::space::MARGIN
		))
		.child(crate::ui::kit::BackButton::new().on_press(move || leave_top()))
		.child(label(words.rift_label(), Step::S2.size(), ASH))
		.child(crate::ui::fitted_title(
			props.site.title(),
			crate::ui::kit::measure(),
			Step::S6,
			PAPER,
		));
	let mut ready_button: Option<Element> = None;
	let is_over = props
		.frame
		.as_ref()
		.is_some_and(|frame| frame.phase.is_over());
	match &props.frame {
		None => {
			column = column.child(crate::ui::status_body(
				words.rift_entering(),
				Step::S3.size(),
				ASH,
			));
		}
		Some(frame) => {
			let status_el = match frame.phase {
				RiftPhase::Sealed => body(words.rift_sealed_title(), Step::S4.size(), PAPER),
				RiftPhase::Failed => {
					crate::ui::wound_words(
						body(words.rift_failed_title(), Step::S4.size(), PAPER),
						Step::S4.size(),
					)
				}
				RiftPhase::Gathering if frame.counting_down => {
					body(
						words.rift_begins(frame.ticks_left / HuntRules::TICK_RATE + 1),
						Step::S4.size(),
						PAPER,
					)
				}
				RiftPhase::Gathering => body(words.rift_waiting(), Step::S4.size(), PAPER),
				RiftPhase::Fight | RiftPhase::Reap => {
					body(words.rift_circle(), Step::S4.size(), PAPER)
				}
			};
			let placing = if state.placer.fix.is_none() {
				if state.placer.still_looking() {
					words.rift_finding()
				} else {
					words.rift_unplaced()
				}
			} else {
				words.rift_no_compass()
			};
			column = column.child(status_el);
			if frame.phase == RiftPhase::Gathering {
				column = column.child(crate::ui::aside(placing));
			}
			let ward_fraction = if frame.ward_max > 0.0 {
				frame.ward / frame.ward_max
			} else {
				0.0
			};
			let ward_pct = format!("{:.0}%", ward_fraction.clamp(0.0, 1.0) * 100.0);
			let meter_w = (crate::ui::kit::measure() - 72.0).clamp(120.0, 260.0);
			let circle_detail = if frame.phase == RiftPhase::Gathering {
				let ready = frame.members.iter().filter(|m| m.ready || m.shade).count() as i64;
				words.rift_ready_count(ready, frame.members.len() as i64)
			} else {
				words.rift_cuts(frame.cuts() as i64, frame.cuts_needed() as i64)
			};
			column = column
				.child(
					View()
						.class("w-full pt-1 gap-1")
						.child(label(words.hunt_ward(), Step::S2.size(), ASH))
						.child(crate::ui::kit::meter_with(
							words.hunt_ward(),
							ward_fraction,
							&ward_pct,
							None,
							meter_w,
							crate::ui::kit::Surface::Vigil,
							crate::theme::seed_for("rift-lobby-ward"),
						)),
				)
				.child(
					View().class("w-full pt-3").child(
						crate::ui::kit::SectionHeading::new(words.rift_circle())
							.detail(circle_detail)
							.view(),
					),
				);
			let mut roster = View().class("w-full");
			for (index, member) in frame.members.iter().enumerate() {
				let name = if is_over && member.shade {
					words.rift_seat_identity(&member.name, words.rift_seat_shade())
				} else if is_over && index as i64 == frame.seat {
					words.rift_seat_identity(&member.name, words.rift_seat_you())
				} else {
					member.name.clone()
				};
				let seat_state = if is_over {
					if !member.standing {
						words.rift_member_cast_out()
					} else if member.cut.is_some() {
						words.rift_member_cut()
					} else {
						words.rift_member_no_cut()
					}
				} else if member.shade {
					words.rift_seat_shade()
				} else if member.ready {
					words.rift_seat_ready()
				} else {
					words.rift_seat_waiting()
				};
				roster = roster.child(crate::ui::kit::StatRow::new(name, seat_state).view());
			}
			column = column.child(roster);
			if frame.phase == RiftPhase::Gathering && !frame.you().is_some_and(|you| you.ready) {
				ready_button = Some(
					crate::ui::kit::Primary::new(words.rift_stand_ready(), spot)
						.test_id("rift-ready")
						// Standing ready is the press the browser needs to
						// follow the phone's turning; the camera is settled
						// first, and readiness follows it.
						.on_press(camera_action(rift, |rift| {
							with_rift_camera(rift, RiftState::ready);
						})),
				);
			}
			if frame.phase.is_over() {
				column = column
					.child(crate::ui::aside(if frame.phase == RiftPhase::Sealed {
						words.rift_sealed_body(props.site.title())
					} else {
						words.rift_failed_body().to_owned()
					}))
					.child(
						crate::ui::kit::StatRow::new(
							words.common_experience(),
							format!("+{}", frame.xp),
						)
						.view(),
					)
					.child(
						crate::ui::kit::StatRow::new(
							words.common_anima(),
							format!("+{}", frame.anima),
						)
						.unruled()
						.view(),
					);
			}
		}
	}

	let mut footer = View().class(format!(
		"w-full max-w-[{}px] self-center shrink-0 px-[{}px] pt-2 pb-safe-offset-4 gap-2",
		crate::theme::space::COLUMN_OUTER,
		crate::theme::space::MARGIN
	));
	if let Some(ready) = ready_button {
		footer = footer.child(ready).child(
			crate::ui::kit::Quiet::new(words.rift_leave())
				.test_id("rift-leave")
				.on_press(move || leave_bottom()),
		);
	} else if is_over {
		footer = footer.child(
			crate::ui::kit::Primary::new(words.rift_leave(), spot)
				.test_id("rift-leave")
				.on_press(move || leave_bottom()),
		);
	} else {
		footer = footer.child(
			crate::ui::kit::Secondary::new(words.rift_leave())
				.test_id("rift-leave")
				.on_press(move || leave_bottom()),
		);
	}

	View()
		.class(format!(
			"absolute inset-0 flex-1 {}",
			crate::theme::class::VIGIL_BG
		))
		.child(ScrollView().class("flex-1 w-full").child(column))
		.child(footer)
}

#[cfg(test)]
mod tests {
	use std::sync::atomic::AtomicUsize;
	use std::sync::atomic::Ordering;

	use leptoskit::reactive::owner::Owner;
	use leptoskit_testing::Finder;
	use leptoskit_testing::WidgetTester;
	use reapers_rules::ReaperClass;
	use reapers_rules::RiftEntrant;
	use reapers_rules::RiftRoom;

	use super::*;

	fn gathering_circle() -> (RiftRoom, usize, RiftViewProps, Arc<AtomicUsize>) {
		let reports = Arc::new(AtomicUsize::new(0));
		let counted = Arc::clone(&reports);
		let site = RiftSite::ALL[0];
		let mut room = RiftRoom::new(site, 42);
		let seat = room
			.join(RiftEntrant {
				name: "Reaper".to_owned(),
				loadout: HuntLoadout::BORROWED,
			})
			.unwrap();
		let props = RiftViewProps {
			site,
			frame: room.frame_for(seat),
			report: Arc::new(move |_| {
				counted.fetch_add(1, Ordering::SeqCst);
			}),
			on_leave: Arc::new(|| {}),
			autoplay: false,
		};
		(room, seat, props, reports)
	}

	fn camera_rift(props: &RiftViewProps) -> Rc<RefCell<RiftState>> {
		clear();
		let rift = rift_for(props);
		{
			let mut state = rift.borrow_mut();
			state.on_frame(props.frame.as_ref().unwrap());
			state.camera = Gate::new(true);
		}
		rift
	}

	#[test]
	fn the_verdict_shows_cuts_instead_of_readiness() {
		let owner = Owner::new();
		owner.with(|| crate::l10n::L10n::new(&[]).provide());
		let words = crate::l10n::En;
		for (phase, width) in [(RiftPhase::Sealed, 320.0), (RiftPhase::Failed, 1280.0)] {
			let (_, _, mut props, _) = gathering_circle();
			let frame = props.frame.as_mut().unwrap();
			frame.phase = phase;
			let mut shade = frame.members[0].clone();
			shade.name = "Echo".to_owned();
			shade.shade = true;
			let player_label =
				words.rift_seat_identity(&frame.members[0].name, words.rift_seat_you());
			let shade_label = words.rift_seat_identity(&shade.name, words.rift_seat_shade());
			let cut = Some(reapers_rules::ReapGrade::Clean);
			if phase == RiftPhase::Sealed {
				frame.members[0].cut = cut;
			} else {
				frame.members[0].standing = false;
				shade.cut = cut;
			}
			frame.members.push(shade);
			frame.members[0].ready = true;
			let screen = owner.clone();
			let tester =
				WidgetTester::new(move || screen.with(|| rift_view(&props)), width, 800.0).unwrap();
			let outcome = if phase == RiftPhase::Sealed {
				words.rift_member_no_cut()
			} else {
				words.rift_member_cast_out()
			};
			for label in [player_label, shade_label] {
				assert!(
					tester.find(&Finder::text(label.to_uppercase())).is_ok(),
					"{label}"
				);
			}
			assert!(tester.find(&Finder::text(outcome)).is_ok());
			assert!(tester.find(&Finder::text(words.rift_member_cut())).is_ok());
			assert!(tester.find(&Finder::text(words.rift_cuts(1, 1))).is_ok());
			assert!(tester.find(&Finder::text(words.rift_seat_ready())).is_err());
		}
	}

	#[test]
	fn the_camera_choice_survives_the_gather_timeout() {
		let owner = Owner::new();
		owner.with(|| crate::l10n::L10n::new(&[]).provide());

		for without_camera in [false, true] {
			let (mut room, seat, mut props, reports) = gathering_circle();
			let rift = camera_rift(&props);
			camera::answer_next_inline(camera::Question::Check, Some(camera::Access::CannotAsk));
			with_rift_camera(&rift, RiftState::ready);
			assert_eq!(rift.borrow().camera.stage(), camera::Stage::Blocked);
			assert!(!rift.borrow().following);

			room.advance(RiftRules::GATHER_LIMIT_TICKS + RiftRules::COUNTDOWN_TICKS);
			assert_eq!(room.phase(), RiftPhase::Fight);
			props.frame = room.frame_for(seat);
			assert!(!props.frame.as_ref().unwrap().you().unwrap().ready);
			let screen = owner.clone();
			let mut tester =
				WidgetTester::new(move || screen.with(|| rift_view(&props)), 390.0, 844.0).unwrap();
			assert!(rift.borrow().arena.controller.is_some());
			assert!(
				tester
					.find(&Finder::test_id("rift-camera-settings"))
					.is_ok()
			);

			if without_camera {
				tester.tap(&Finder::test_id("rift-camera-without")).unwrap();
			} else {
				camera::answer_next_inline(camera::Question::Status, Some(camera::Access::Granted));
				tester.tap(&Finder::test_id("rift-camera-check")).unwrap();
			}

			assert!(tester.find(&Finder::test_id("rift-camera")).is_err());
			let state = rift.borrow();
			assert!(state.following);
			assert_eq!(state.shared.camera_declined.get(), without_camera);
			assert_eq!(reports.load(Ordering::SeqCst), 0);
		}
	}

	#[test]
	fn a_permission_check_returning_during_combat_leaves_allow_to_the_player() {
		let (mut room, seat, props, reports) = gathering_circle();
		let rift = camera_rift(&props);
		let mut state = rift.borrow_mut();
		let check = state.ready().unwrap();

		room.advance(RiftRules::GATHER_LIMIT_TICKS + RiftRules::COUNTDOWN_TICKS);
		state.on_frame(&room.frame_for(seat).unwrap());

		assert!(
			state
				.camera_answered(check.generation, Some(camera::Access::CanAsk))
				.is_none()
		);
		assert_eq!(state.camera.stage(), camera::Stage::Denied);
		assert!(!state.following);
		assert_eq!(reports.load(Ordering::SeqCst), 0);
	}

	#[test]
	fn a_closed_rift_ignores_its_camera_actions_and_replies() {
		for retired in [false, true] {
			let (_, _, mut props, reports) = gathering_circle();
			let rift = camera_rift(&props);
			let check = rift.borrow_mut().ready().unwrap();
			let without = camera_action(&rift, |rift| rift.borrow_mut().without_camera());

			if retired {
				props.frame.as_mut().unwrap().seed += 1;
				assert!(!Rc::ptr_eq(&rift_for(&props), &rift));
			} else {
				let frame = props.frame.as_mut().unwrap();
				frame.phase = RiftPhase::Failed;
				rift.borrow_mut().on_frame(frame);
			}

			without();
			let mut state = rift.borrow_mut();
			state.camera_answered(check.generation, Some(camera::Access::Granted));
			assert!(!state.shows_camera_panel());
			assert!(!state.following);
			assert!(!state.camera.without());
			assert!(!state.camera.granted());
			assert_eq!(reports.load(Ordering::SeqCst), 0);
		}
	}

	#[test]
	fn an_inline_camera_grant_readies_a_rift_seat_once() {
		let (_, _, props, reports) = gathering_circle();
		let rift = camera_rift(&props);
		camera::answer_next_inline(camera::Question::Check, Some(camera::Access::Granted));

		with_rift_camera(&rift, RiftState::ready);

		assert!(rift.borrow().following);
		assert_eq!(reports.load(Ordering::SeqCst), 1);
	}

	#[test]
	fn a_ready_seat_waits_for_the_camera_before_it_follows() {
		let (_, _, props, reports) = gathering_circle();
		let rift = camera_rift(&props);
		let mut state = rift.borrow_mut();
		state.ready();

		assert_eq!(state.camera.stage(), camera::Stage::Checking);
		assert!(!state.following, "no session starts behind the panel");
		assert_eq!(reports.load(Ordering::SeqCst), 0);

		let asked = state.camera.asked();
		state.camera_answered(asked, Some(camera::Access::Granted));

		assert!(state.following);
		assert_eq!(reports.load(Ordering::SeqCst), 1, "ready goes up once");
	}

	#[test]
	fn a_stalled_camera_look_does_not_hold_the_seat_in_a_question() {
		let (_, _, props, reports) = gathering_circle();
		let rift = camera_rift(&props);
		let mut state = rift.borrow_mut();
		state.ready();
		let checked = state.camera.asked();
		assert_eq!(state.camera.stage(), camera::Stage::Checking);

		for _ in 0..190 {
			state.tick(1.0 / 30.0);
		}
		assert_eq!(state.camera.stage(), camera::Stage::Unavailable);
		assert!(!state.following);

		state.camera_answered(checked, Some(camera::Access::Granted));
		assert!(!state.following, "the abandoned look's answer is stale");
		assert_eq!(reports.load(Ordering::SeqCst), 0);

		let checked = state
			.ask_camera(camera::Question::Status)
			.expect("check again");
		assert!(
			state
				.camera_answered(checked.generation, Some(camera::Access::Unknown))
				.is_none(),
			"a status retry never queues a prompt"
		);
		assert_eq!(state.camera.stage(), camera::Stage::Denied);
		assert_eq!(reports.load(Ordering::SeqCst), 0);

		let asked = state
			.ask_camera(camera::Question::Request)
			.expect("explicit Allow");
		state.camera_answered(asked.generation, Some(camera::Access::Granted));
		assert!(state.following);
		assert_eq!(reports.load(Ordering::SeqCst), 1, "ready goes up once");
	}

	#[test]
	fn a_rift_prints_in_its_reapers_spot() {
		for class in [ReaperClass::Ferryman, ReaperClass::Mourner] {
			let props = RiftViewProps {
				site: RiftSite::ALL[0],
				frame: None,
				report: Arc::new(|_| {}),
				on_leave: Arc::new(|| {}),
				autoplay: false,
			};
			let rift = RiftState::new(
				&props,
				HuntLoadout {
					reaper_class: class,
					..HuntLoadout::BORROWED
				},
			);
			assert_eq!(rift.arena.spot, crate::ink::light(class), "{class:?}");
		}
	}

	#[test]
	fn circle_bar_floods_completed_cut_in_solid_key() {
		fn count_key_fills(
			element: &Element,
			key_color: leptoskit::native::Color,
			fills: &mut usize,
		) {
			if let Some(drawing) = &element.props.drawing {
				for path in drawing.paths() {
					if path.fill_color() == Some(key_color)
						&& path
							.data()
							.commands()
							.contains(&leptoskit::native::vector::PathCommand::Close)
					{
						*fills += 1;
					}
				}
			}
			for child in &element.children {
				count_key_fills(child, key_color, fills);
			}
		}
		let bar = circle_bar(1.0, true, true, 1);
		let mut closed_key_fills = 0usize;
		let key_color = crate::hunt::overlay::colour(KEY, 1.0);
		count_key_fills(&bar, key_color, &mut closed_key_fills);
		assert!(
			closed_key_fills >= 1,
			"completed circle_bar must render a closed solid KEY flood fill"
		);
	}
}
