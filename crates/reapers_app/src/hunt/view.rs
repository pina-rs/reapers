//! One hunt, from the threshold to the reap: the Flutter `HuntScreen`, less
//! the books (the route settles what it reports).
//!
//! The hunt lives between renders in [`HuntState`]: the arena and its husk,
//! the sigil being traced, the room being read, and the platform's pose.
//! [`crate::render::ticker`] moves it on once a displayed frame while it is
//! on screen, and the screen is drawn again only when something on it
//! changed.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use leptoskit::prelude::*;
use reapers_rules::ClassPerk;
use reapers_rules::Difficulty;
use reapers_rules::Gait;
use reapers_rules::GuestProject;
use reapers_rules::HuntLog;
use reapers_rules::HuntOutcome;
use reapers_rules::HuntPlan;
use reapers_rules::HuntSim;
use reapers_rules::HuntStats;
use reapers_rules::RoomGrid;
use reapers_rules::Sigil;
use reapers_rules::SigilEvent;
use reapers_rules::SigilLight;
use reapers_rules::SigilTrace;
use reapers_rules::Vec3;
use reapers_rules::radians;
use reapers_rules::wrap_angle;
use reapers_world::ArPose;
use reapers_world::RoomGridBuilder;
use reapers_world::RoomSurvey;
use reapers_world::sigil_plan;

use super::arena::Arena;
use super::camera;
use super::camera::Gate;
use super::controller::Fight;
use super::controller::HuntController;
use super::controller::PauseStatus;
use super::headset;
use super::hud::Banner;
use super::hud::Telling;
use super::hud::at_top;
use super::hud::banner_for;
use super::hud::knock_for;
use super::hud::leave_button;
use super::hud::leave_rule;
use super::hud::leave_spacer;
use super::hud::paper_slip;
use super::hud::status;
use super::hud::status_view;
use super::lessons::Learned;
use super::lessons::Teacher;
use super::overlay::Lens;
use super::overlay::NextLight;
use super::overlay::Sketch;
use super::overlay::fight;
use super::overlay::frame_class;
use super::overlay::husk_ring;
use super::overlay::level_guide;
use super::overlay::point_to;
use super::overlay::sigil;
use super::pose::LivePose;
use super::pose::Sensor;
use super::pose::Tracking;
use super::room::room;
use super::virtual_room::VirtualRoom;
use super::xr::Shared;
use super::xr::follow;
#[cfg(any(debug_assertions, test))]
use crate::dev::room_overlay::RoomOverlay;
use crate::l10n::Messages;
use crate::l10n::use_l10n;
use crate::lookups::difficulty_name;
use crate::platform;
use crate::platform::Prefs;
use crate::render::pointer::Gesture;
use crate::render::pointer::on_gesture;
use crate::render::scene::HUNT;
use crate::seams::HuntBrief;
use crate::seams::HuntViewProps;
use crate::seams::viewmodel_marks;
use crate::seams::viewmodel_view;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::Step;
use crate::theme::roman_numeral;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::kit::Chip;
use crate::ui::kit::Slip;
use crate::ui::label;

/// How long acquisition gets before the player is offered another way in.
/// In practice this includes the time before the first light can hang.
const SKIP_AFTER: f64 = 10.0;
/// How long the platform is waited on for its first pose before the drag is
/// taken as the source in use. The player is told the phone is finding its
/// bearings while this runs, so it is never a silent wait. A practice hunt
/// waits less: its stray is already close, and the point is to see it.
const SIGIL_WAIT_SECONDS: f64 = 3.0;
/// How long a practice hunt waits for the platform before the drag takes
/// over. See [`SIGIL_WAIT_SECONDS`].
const PRACTICE_WAIT_SECONDS: f64 = 1.5;
/// How long a practice's single light asks the phone to rest on it. Short
/// enough that a player who does not know the ritual sees the stray almost
/// at once, long enough that a still phone fills it rather than flickering.
const PRACTICE_HOLD_SECONDS: f64 = 0.35;
/// How long a practice on a phone whose camera is reading the room waits
/// for the first charted picture before it places the stray in the open
/// room instead. The platform's orientation and its depth arrive far
/// apart on a cold Seeker: after the app was stopped, four seconds passed
/// with no depth at all, then the first look answered all 336 of its rays
/// from estimated depth by about five seconds, at 200 to 312 ms a look.
/// Seven seconds leaves that cold camera room to be charted without
/// making a phone that reads no depth wait long, and a charted room ends
/// the wait at once.
const PRACTICE_GRID_WAIT_SECONDS: f64 = 7.0;
/// A cold device can correct its heading after the first light starts filling.
const PRACTICE_REHANG_SECONDS: f64 = 0.6;
/// Ignore ordinary aiming corrections during the startup window.
const PRACTICE_REHANG_DEGREES: f64 = 35.0;
/// How near the ring must come to a practice's light, before difficulty
/// widens it, in degrees. Much wider than any sigil's: the one light is a
/// welcome, not a test.
const PRACTICE_REACH_DEGREES: f64 = 14.0;
/// How far above or below the middle of the view a practice's light may hang.
/// The light marks the way to the stray rather than its exact body, so a
/// phone held level can rest on it without first being tilted at the floor.
const PRACTICE_CUE_LEAD_DEGREES: f64 = 8.0;
/// Half the arc a practice's stray keeps to. The rules refuse a plan
/// narrower than 100 degrees; this leaves the whole arc the stray is drawn
/// out in.
const PRACTICE_HALF_WIDTH_DEGREES: f64 = 55.0;
/// How near the edge of the screen a light may hang and still count as in
/// view, as a share of the screen. A light at the very edge is not in view
/// for a player who has just raised the phone, whether it is a practice's
/// one light or the first of a sigil.
const VIEW_EDGE_MARGIN: f64 = 0.02;

/// How long the platform is waited on before the drag is taken as the
/// source in use, which a practice does not wait as long for.
const fn wait_for_platform(practice: bool) -> f64 {
	if practice {
		PRACTICE_WAIT_SECONDS
	} else {
		SIGIL_WAIT_SECONDS
	}
}
/// How long a banner stays.
const BANNER_SECONDS: f64 = 1.3;
/// How wide the arc a hunt that plays itself in a drawn room is fought in,
/// either side of straight ahead.
const AUTOPLAY_ARC: f64 = reapers_rules::radians(80.0);
/// How long a finished hunt waits, at most, for its husk to come apart
/// before it is handed to the books.
const LINGER_SECONDS: f64 = 2.4;
/// The fastest the screen's 2D overlay and HUD are drawn: once a frame on a
/// display of up to 120 frames a second. The 3D moves on every frame the
/// display draws, but drawing the overlay again rebuilds the screen's whole
/// tree, so it is kept to the display's own cadence and never more than
/// this. A frame that comes sooner than this after the last drawing is not
/// lost: the time it saved is kept toward the next one, so a display whose
/// frames jitter either side of 120 Hz still draws every one rather than
/// every other one. A change made while no drawing is due is drawn on the
/// first frame that is, because its fingerprint still differs.
const REDRAW_SECONDS: f64 = 1.0 / 120.0;

/// Where a hunt has got to.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
	/// At the threshold: what the husk is, and the button to begin.
	Briefing,
	/// The phone is finding the pose the sigil will hang around. This is
	/// short, and says what it is waiting for.
	Aligning,
	/// Tracing the husk's sigil, while the room is read.
	Tracing(SigilTrace),
	/// The fight.
	Fighting,
	/// Over, and handed to the books.
	Finished,
}

/// A practice's one light, hung near where the stray will come out.
///
/// A practice does not ask for the rarity's seeded sigil: it is the first
/// hunt, and its point is to see a husk. The stray is still drawn from the
/// seed, inside a plan the phone has read, and its first place is turned so
/// it is where the player is looking. The light is put on that bearing,
/// tipped towards the middle of the view, so resting on it brings the
/// creature out rather than asking a level phone to aim at the floor.
struct PracticeCue {
	/// The device heading the light was placed for.
	heading: f64,
	/// The actual spawn in the plan's frame.
	position: Vec3,
	/// The bearing to the spawn from the eye that placed the light.
	direction: Vec3,
	/// The light being traced, near `direction` and on the same bearing.
	sigil: Sigil,
	/// The plan, including any compatible walking grid, that placed the stray.
	plan: HuntPlan,
	/// Whether the plan's room is the graveyard's drawn stone rather than a
	/// room the platform read.
	stone: bool,
	/// The platform origin in which the plan and walking grid were read.
	room_frame: Option<[f64; 3]>,
}

/// Everything a hunt keeps between renders.
#[allow(
	clippy::struct_excessive_bools,
	reason = "each is one thing the hunt is doing"
)]
pub struct HuntState {
	pub brief: HuntBrief,
	pub difficulty: Difficulty,
	pub autoplay: bool,
	pub stage: Stage,
	audio: Option<crate::state::Game>,
	pub arena: Arena,
	pub shared: Shared,
	on_finished: Arc<dyn Fn(HuntLog, HuntOutcome) + Send + Sync>,
	banner: Option<(Banner, f64)>,
	/// Seconds since the hunt opened.
	seconds: f64,
	/// Seconds spent finding a pose to hang the sigil or tracing in practice.
	acquiring_for: f64,
	/// Seconds a camera-read practice has spent waiting for the first
	/// picture of the room before it admits a cue in the open room.
	acquiring_grid_for: f64,
	/// Whether the sigil was hung from the drag because the platform had
	/// not answered. If it answers before a light has begun to fill, the
	/// first light is hung again where the player now faces.
	sigil_on_drag: bool,
	/// The practice's candidate, frozen when the light hangs.
	practice: Option<PracticeCue>,
	/// An early correction can replace the admitted practice cue once.
	practice_rehung: bool,
	/// The practice's drawn view after the player skips an unusable room.
	practice_drag: Option<LivePose>,
	/// A size the tests play the hunt at, instead of the platform's: a
	/// phone held in landscape reports a different viewport.
	#[cfg(test)]
	pub size_override: Option<(f64, f64)>,
	over_for: f64,
	mounted: u32,
	ticking: bool,
	/// Bumped whenever something on screen changed.
	drawn: RwSignal<u64>,
	/// What was last drawn, so a still screen is not drawn again.
	fingerprint: u64,
	/// Display seconds saved toward the next drawing, at most two
	/// [`REDRAW_SECONDS`]: enough to keep a display's jitter around 120 Hz
	/// from halving the overlay's cadence, and no more, so a stall cannot
	/// burst a run of drawings.
	redraw_credit: f64,
	/// The view's size in layout units.
	pub size: (f64, f64),
	/// The room drawn by hand the hunt is played in, with
	/// `REAPERS_DRAWN_ROOM`.
	#[cfg(any(debug_assertions, test))]
	room: Option<reapers_world::DrawnRoom>,
	/// The drawn room's pictures still to read, one a tick, so that
	/// opening a hunt never reads all ten in the one callback.
	#[cfg(any(debug_assertions, test))]
	drawn_scan: Option<crate::dev::drawn_room::Scan>,
	/// The graveyard's own stone, when no camera is reading a room: the
	/// altar and step a walker crosses, and the same stone drawn over the
	/// printed graveyard.
	terrain: Option<VirtualRoom>,
	/// The stone the same room stands on in a virtual headset's scene,
	/// taken from `terrain` and placed at the tracked origin.
	headset_ground: Option<headset::Terrain>,
	/// The marks that stand in for the panel HUD on a headset.
	headset_cues: Option<headset::Cues>,
	/// The room's grid drawn over the fight, with `REAPERS_ROOM_OVERLAY`.
	#[cfg(any(debug_assertions, test))]
	overlay: Option<RoomOverlay>,
	/// What a practice teaches through the caption, until it is learned.
	teacher: Option<Teacher>,
	/// Where what was learned is kept.
	prefs: Option<Rc<dyn Prefs>>,
	/// The camera's permission, settled before the platform is followed.
	camera: Gate,
	/// Whether `follow` has been called: the platform is followed once, and
	/// a second press of the blade starts nothing.
	started: bool,
	/// How many hunts this state has started: a duplicate would follow the
	/// platform twice and hold the camera behind itself.
	#[cfg(test)]
	starts: u32,
}

thread_local! {
	static CURRENT: RefCell<Option<Rc<RefCell<HuntState>>>> = const { RefCell::new(None) };
}

/// Tears down any active hunt view state so its ticker and XR session stop
/// immediately and the next hunt starts fresh.
pub fn clear() {
	if let Some(hunt) = CURRENT.with_borrow_mut(Option::take) {
		let mut state = hunt.borrow_mut();
		state.retire();
		state.mounted = 0;
	}
}

/// How many times the active hunt view has triggered a reactive DOM rebuild.
pub fn drawn_count() -> u64 {
	CURRENT.with_borrow(|hunt| {
		hunt.as_ref()
			.map_or(0, |hunt| hunt.borrow().drawn.get_untracked())
	})
}

/// Leaves the hunt on screen cleanly through the hunt screen when a [`Game`]
/// context is available, or falls back to router back.
fn retreat(audio: Option<crate::state::Game>) {
	if let Some(game) = audio {
		crate::screens::hunt::leave(game);
	} else {
		clear();
		crate::screens::back_or_home();
	}
}

/// Moves the hunt on screen on by `seconds`, a tick at a time, as the
/// ticker would: for a host with no timer, and the tests. Answers whether
/// it has been handed to the books.
pub fn play_on(seconds: f64) -> bool {
	let Some(hunt) = current() else {
		return false;
	};
	let mut left = seconds;
	while left > 0.0 && hunt.borrow().stage != Stage::Finished {
		let query = hunt.borrow_mut().tick(HuntController::TICK_SECONDS);
		camera::dispatch(&hunt, query, HuntState::camera_answered);
		left -= HuntController::TICK_SECONDS;
	}
	hunt.borrow().stage == Stage::Finished
}

/// Hands `gesture` to the hunt on screen, as the browser's pointer does,
/// with the hunt borrowed: for the tests, which have no pointer.
pub fn feel(gesture: Gesture) {
	if let Some(hunt) = current() {
		hunt.borrow_mut().gesture(gesture);
	}
}

/// The hunt on screen, if any.
fn current() -> Option<Rc<RefCell<HuntState>>> {
	CURRENT.with_borrow(Clone::clone)
}

fn with_hunt(action: impl FnOnce(&mut HuntState)) {
	if let Some(hunt) = current() {
		action(&mut hunt.borrow_mut());
	}
}

fn with_hunt_camera(action: impl FnOnce(&mut HuntState) -> Option<camera::Query>) {
	if let Some(hunt) = current() {
		let query = action(&mut hunt.borrow_mut());
		camera::dispatch(&hunt, query, HuntState::camera_answered);
	}
}

/// The game's words, for what the hunt says between renders, where there
/// is no component to ask.
fn words() -> &'static dyn Messages {
	crate::app::messages()
}

impl HuntState {
	fn new(props: &HuntViewProps) -> Self {
		let size = platform::viewport();
		let game = leptoskit::reactive::owner::use_context::<crate::state::Game>();
		// The hunt draws its own transparent picture until a live session
		// reports the camera's. A native build must not ask for the camera's
		// backdrop before there is a frame: the host then treats the scene as
		// a camera view and draws it behind the page, husk and all, while the
		// HUD and the drawn room still show.
		let mut arena = Arena::new(
			HUNT,
			props.brief.nft.collection.vessel(),
			&props.brief.nft,
			size.0 / size.1,
			false,
		);
		arena.height = size.1;
		arena.spot = if game.is_some() {
			crate::ui::light()
		} else {
			crate::ink::light(props.brief.loadout.reaper_class)
		};
		let shared = Shared {
			environment: arena.environment.clone(),
			// A hunt may use a headset's passthrough or virtual room; a
			// rift keeps the session it has always used.
			solo: true,
			scene: Some(arena.scene.id().0),
			..Shared::default()
		};
		let prefs = game.map(|game| game.prefs());
		let teacher = props.brief.is_practice().then(Teacher::default);
		if teacher.is_some()
			&& let Some(prefs) = prefs.clone()
		{
			platform::spawn(async move {
				let Ok(Some(value)) = prefs.get(Learned::KEY).await else {
					return;
				};
				let Some(bits) = value.as_u64().and_then(|bits| u8::try_from(bits).ok()) else {
					return;
				};
				with_hunt(|hunt| {
					if let Some(teacher) = hunt.teacher.as_mut() {
						teacher.recall(Learned::from_bits(bits));
					}
				});
			});
		}
		Self {
			brief: props.brief,
			difficulty: props.difficulty,
			autoplay: props.autoplay,
			stage: Stage::Briefing,
			audio: game,
			arena,
			shared,
			on_finished: props.on_finished.clone(),
			banner: None,
			seconds: 0.0,
			acquiring_for: 0.0,
			acquiring_grid_for: 0.0,
			sigil_on_drag: false,
			practice: None,
			practice_rehung: false,
			practice_drag: None,
			#[cfg(test)]
			size_override: None,
			over_for: 0.0,
			mounted: 0,
			ticking: false,
			drawn: crate::ui::lasting(|| RwSignal::new(0)),
			fingerprint: 0,
			redraw_credit: 0.0,
			size,
			#[cfg(any(debug_assertions, test))]
			room: crate::dev::drawn_room::room(),
			#[cfg(any(debug_assertions, test))]
			drawn_scan: None,
			terrain: None,
			headset_ground: None,
			headset_cues: None,
			#[cfg(any(debug_assertions, test))]
			overlay: None,
			teacher,
			prefs,
			camera: Gate::new(camera::asks()),
			started: false,
			#[cfg(test)]
			starts: 0,
		}
	}

	/// Whether a hand-drawn dev room is active.
	#[cfg_attr(
		not(any(debug_assertions, test)),
		allow(clippy::unused_self, reason = "drawn room is debug/test only")
	)]
	fn has_drawn_room(&self) -> bool {
		#[cfg(any(debug_assertions, test))]
		{
			self.room.is_some()
		}
		#[cfg(not(any(debug_assertions, test)))]
		{
			false
		}
	}

	/// Stops this hunt for good: nothing an answer arrives for may start it,
	/// and the camera question it left in flight is dropped rather than
	/// answered later.
	fn retire(&mut self) {
		self.shared.done.set(true);
		self.shared.controls.borrow_mut().release();
		self.camera.abandon();
		#[cfg(any(debug_assertions, test))]
		{
			self.drawn_scan = None;
		}
	}

	/// Keeps what this practice has taught, unless it played itself.
	fn remember(&self) {
		let (Some(prefs), Some(teacher)) = (self.prefs.clone(), self.teacher.as_ref()) else {
			return;
		};
		if self.autoplay {
			return;
		}
		let bits = teacher.learned().bits();
		platform::spawn(async move {
			let _ = prefs.set(Learned::KEY, serde_json::Value::from(bits)).await;
		});
	}

	/// The fight for this husk, inside `plan`.
	fn sim(&self, plan: HuntPlan) -> Option<HuntSim> {
		let stats = HuntStats::derive(&self.brief.loadout, 1.0).ok()?;
		HuntSim::new(
			self.brief.seed,
			self.brief.nft.collection.vessel(),
			self.brief.nft.rarity(),
			self.brief.nft.rarity().ward(),
			&stats,
			plan,
			self.difficulty,
		)
		.ok()
	}

	/// Whether this hunt is played in the graveyard's own stone: on foot,
	/// with no real room in front of the player. A picture the platform
	/// shows, a headset's passthrough, or a room it has scanned is always
	/// the room the fight uses. A positional source, even one not yet
	/// reliable, is a camera seeing the room, so it is handed no stone
	/// before its first picture arrives; only a virtual headset, whose room
	/// the game draws, is the exception. A phone that asks about its camera
	/// is not handed the stone until its session says there is no picture,
	/// so a grant that opens late is never printed over.
	fn graveyard_allowed(&self) -> bool {
		let live = self.shared.live.borrow();
		let draws_room =
			live.presentation() == headset::Presentation::Vr || live.world_tracking().is_none();
		self.started
			&& self.brief.nft.collection.vessel().gait() == Gait::Ground
			&& !self.has_drawn_room()
			&& draws_room
			&& !live.sees_real_room()
			&& !self.has_real_room()
			&& (!camera::asks()
				|| self.autoplay
				|| self.camera.without()
				|| self.shared.active.get())
	}

	/// Whether a camera has read this hunt a room, picture by picture or
	/// cell by cell. That room is never replaced by drawn stone.
	fn has_real_room(&self) -> bool {
		self.shared
			.survey
			.borrow()
			.as_ref()
			.is_some_and(|survey| survey.pictures() > 0)
			|| self
				.shared
				.grid
				.borrow()
				.as_ref()
				.is_some_and(|grid| grid.frames() > 0)
	}

	/// Whether this practice is on a phone whose camera is on, whose session
	/// can read the room's depth, and whose first picture has not arrived
	/// yet. Only a ground husk walks the grid, and only a camera reads one:
	/// a room drawn by hand, a headset's virtual room, a drag, the browser
	/// and a phone with only a picture place their stray at once. The
	/// session's depth is known when it opens, before its first depth frame
	/// arrives, so the wait starts with the orientation it races.
	fn practice_waits_for_grid(&self) -> bool {
		let live = self.shared.live.borrow();
		self.brief.is_practice()
			&& !self.autoplay
			&& self.started
			&& !self.has_drawn_room()
			&& self.brief.nft.collection.vessel().gait() == Gait::Ground
			&& self.shared.active.get()
			&& live.camera
			&& live.can_read_depth
			&& !self.has_real_room()
	}

	/// Whether a waiting practice has waited long enough for a picture that
	/// never came. A frame's share of a second is not exact, so a wait that
	/// is a rounding short of its bound has ended.
	fn practice_grid_wait_over(&self) -> bool {
		self.acquiring_grid_for + 1e-6 >= PRACTICE_GRID_WAIT_SECONDS
	}

	/// Whether a camera practice is still inside its wait for the room's
	/// first charted picture. A charted room, or the wait running out, ends
	/// it at once.
	fn waiting_for_camera_room(&self) -> bool {
		self.stage == Stage::Aligning
			&& self.practice_waits_for_grid()
			&& !self.practice_grid_wait_over()
	}

	/// The stone to draw now: nothing over a camera's picture or a headset's
	/// passthrough, and nothing over a room a camera read.
	fn graveyard(&self) -> Option<&VirtualRoom> {
		self.terrain
			.as_ref()
			.filter(|_| !self.shared.live.borrow().sees_real_room() && !self.has_real_room())
	}

	/// The sigil that draws this husk out, as forgiving as the difficulty.
	fn sigil(&self) -> Sigil {
		Sigil::draw(
			self.brief.seed,
			&self.brief.nft.rarity().sigil(),
			self.brief.nft.collection.vessel().gait(),
			self.difficulty,
		)
	}

	fn lens(&self) -> Lens {
		Lens {
			width: self.size.0,
			height: self.size.1,
			pose: self.arena.pose(self.view_pose()),
			fov: self.arena.view_fov(),
			eye: self.arena.eye(),
		}
	}

	fn view_pose(&self) -> ArPose {
		self.practice_drag
			.as_ref()
			.map_or_else(|| self.shared.live.borrow().pose(), LivePose::pose)
	}

	/// The threshold is crossed. The camera's permission is settled first,
	/// because a session that opens without its picture stays that way for
	/// the whole hunt; a hunt that plays itself, and a host with nothing to
	/// ask, go straight on. The first look is the OS's own state, never its
	/// prompt: a camera the player already granted opens at once, where the
	/// second hunt used to ask again.
	fn begin(&mut self) -> Option<camera::Query> {
		if self.started {
			return None;
		}
		if self.autoplay || self.camera.is_open() {
			self.start_hunt();
			return None;
		}
		self.ask_camera(camera::Question::Check)
	}

	/// The platform is asked for (this is a press, which browsers ask for),
	/// and the sigil waits for the pose of the source actually in use. A hunt
	/// that plays itself has no sigil to trace.
	fn start_hunt(&mut self) {
		if self.started {
			return;
		}
		self.started = true;
		#[cfg(test)]
		{
			self.starts += 1;
		}
		// A hunt without the camera's picture never asks a session for it,
		// and never opens it behind the player's back when a grant arrives.
		self.shared.camera_declined.set(self.camera.without());
		follow(&self.shared);
		let vessel = self.brief.nft.collection.vessel();
		// A new reading starts its own frame: the first picture it accepts
		// places the room.
		self.shared.room_frame.set(None);
		// A room drawn by hand is read a picture at a time in `tick`, through
		// the same survey pass the camera's own pictures take. Reading all ten
		// here exhausted the Wasm guest's fuel on a phone, so opening a hunt
		// only starts the scan.
		let survey = RoomSurvey::new(vessel);
		let grid = (vessel.gait() == Gait::Ground).then(RoomGridBuilder::new);
		#[cfg(any(debug_assertions, test))]
		{
			self.drawn_scan = self.room.as_ref().map(crate::dev::drawn_room::scan);
		}
		*self.shared.survey.borrow_mut() = Some(survey);
		// A husk that walks reads the room cell by cell as well, to walk
		// across its furniture. One that flies keeps to its own air.
		*self.shared.grid.borrow_mut() = grid;
		#[cfg(any(debug_assertions, test))]
		let scanning_drawn = self.drawn_scan.is_some();
		#[cfg(not(any(debug_assertions, test)))]
		let scanning_drawn = false;
		if self.autoplay && !scanning_drawn {
			// A hunt that plays itself has no sigil to trace. A walker in
			// the graveyard keeps to the lane ahead. A drawn room is fought
			// in once its ten pictures have been read, a tick at a time.
			let plan = if vessel.gait() == Gait::Ground && self.graveyard_allowed() {
				HuntPlan::between(-AUTOPLAY_ARC, AUTOPLAY_ARC)
			} else {
				HuntPlan::OPEN
			};
			self.engage(plan);
			return;
		}
		self.stage = Stage::Aligning;
		self.acquiring_for = 0.0;
		self.acquiring_grid_for = 0.0;
	}

	/// Reads the drawn room's next picture into the survey and walking grid,
	/// the way the camera's own pictures arrive. Answers whether it took one;
	/// the tick after the tenth lets the hunt past, to fight in what they
	/// charted or to hang its sigil there.
	#[cfg(any(debug_assertions, test))]
	fn read_drawn_picture(&mut self) -> bool {
		if self.stage != Stage::Aligning {
			return false;
		}
		let Some(scan) = self.drawn_scan.as_mut() else {
			return false;
		};
		let Some(picture) = scan.next() else {
			self.drawn_scan = None;
			return false;
		};
		if scan.is_done() {
			self.drawn_scan = None;
		}
		let mut survey = self.shared.survey.borrow_mut();
		if let Some(survey) = survey.as_mut() {
			let mut grid = self.shared.grid.borrow_mut();
			survey.add_with_grid(&picture, grid.as_mut());
		}
		true
	}

	/// Records the question for dispatch after releasing the hunt's borrow.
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
		if self.shared.done.get() {
			return None;
		}
		if self.camera.expire(camera::clock(self.seconds)) {
			self.drawn.update(|drawn| *drawn += 1);
		}
		match self.camera.answer(asked, answer) {
			camera::Answer::Stale => return None,
			camera::Answer::Request => return self.ask_camera(camera::Question::Request),
			camera::Answer::Settled => {}
		}
		// A grant that arrives while a session is already running without
		// the picture asks that session for it again, rather than needing a
		// hunt that starts after it.
		if answer == Some(camera::Access::Granted)
			&& self.shared.active.get()
			&& {
				let live = self.shared.live.borrow();
				!live.camera && !live.presentation().is_headset()
			}
			&& !self.camera.without()
		{
			self.shared.reopen_camera.set(true);
		}
		if self.camera.is_open() {
			self.start_hunt();
		}
		self.drawn.update(|drawn| *drawn += 1);
		None
	}

	/// Looks at the camera again while the player is in the settings, or
	/// while a running session has no picture to show. A question the
	/// platform never answers is given up on first, so a stalled host cannot
	/// hold the panel in a question of its own.
	fn poll_camera(&mut self) -> Option<camera::Query> {
		let seconds = camera::clock(self.seconds);
		if self.camera.expire(seconds) {
			self.drawn.update(|drawn| *drawn += 1);
		}
		if self.autoplay {
			return None;
		}
		let live_without_picture = {
			let live = self.shared.live.borrow();
			self.started
				&& self.shared.active.get()
				&& !live.camera
				&& !live.presentation().is_headset()
		};
		let question = self.camera.due(seconds, live_without_picture)?;
		self.ask_camera(question)
	}

	/// The player chose the sensors and a finger: the hunt begins, and no
	/// session asks for the camera's picture.
	fn without_camera(&mut self) {
		self.camera.without_camera();
		self.start_hunt();
		self.drawn.update(|drawn| *drawn += 1);
	}

	/// The plan a practice's stray is drawn out inside: the room so far,
	/// around `centre`, with the platform's own floor when it has one.
	fn practice_plan(&self, centre: f64, half_width: f64) -> (HuntPlan, Option<[f64; 3]>) {
		let survey = self.shared.survey.borrow();
		if let Some(survey) = survey.as_ref().filter(|survey| survey.pictures() > 0) {
			let mut plan = survey.plan_within(centre, half_width);
			plan.room = self
				.shared
				.grid
				.borrow()
				.as_ref()
				.filter(|grid| grid.frames() > 0)
				.cloned()
				.map(RoomGridBuilder::finish)
				.filter(|grid| i32::from(grid.eye_height_centimetres) == plan.eye_centimetres);
			return (plan, self.shared.room_frame.get());
		}

		let live = self.shared.live.borrow();
		let mut plan = HuntPlan::between(centre - half_width, centre + half_width);
		if let Some(height) = live.eye_height {
			plan.eye_centimetres = (height * 100.0).round().clamp(
				f64::from(HuntPlan::MIN_EYE_CENTIMETRES),
				f64::from(HuntPlan::MAX_EYE_CENTIMETRES),
			) as i32;
		}
		if self.graveyard_allowed() {
			VirtualRoom::for_plan(&plan).attach(&mut plan);
		}
		(plan, live.position)
	}

	/// Where a practice's one light hangs: near the stray's own first place.
	/// The plan's arc is turned by the seeded offset so the stray comes out
	/// where the phone points now, and the light is put on that bearing,
	/// tipped towards the middle of the view.
	fn practice_cue(&mut self, pose: ArPose) -> Option<PracticeCue> {
		self.terrain = None;

		if !practice_heading_usable(pose.forward) {
			return None;
		}

		let half_width = radians(PRACTICE_HALF_WIDTH_DEGREES);
		let ahead = pose.forward.yaw();
		let plain = self.sim(HuntPlan::between(ahead - half_width, ahead + half_width))?;
		let offset = wrap_angle(plain.pose().yaw() - plain.plan().centre());

		// A measured floor can move the walker to a nearby cell, so aim
		// the cue from the actual simulation after the grid is attached.
		let turned = wrap_angle(ahead - offset);
		let (plan, room_frame) = self.practice_plan(turned, half_width);
		let (sim, room_frame) = if let Some(sim) = self.sim(plan.clone()) {
			(sim, room_frame)
		} else if let Some(sim) = self.sim(HuntPlan { room: None, ..plan }) {
			(sim, room_frame)
		} else {
			let open = HuntPlan::between(turned - half_width, turned + half_width);
			(self.sim(open)?, self.shared.live.borrow().position)
		};
		let stone = self.graveyard_allowed() && sim.plan().room.is_some();
		if stone {
			self.terrain = Some(VirtualRoom::for_plan(sim.plan()));
		}
		let position = sim.pose().position;
		let eye = room_frame.map_or(Vec3::ZERO, |frame| self.arena.eye_in_room(frame));
		let direction = (position - eye).normalized();
		let offset = wrap_angle(direction.yaw() - sim.plan().centre());
		let lead = radians(PRACTICE_CUE_LEAD_DEGREES);
		let pitch = direction
			.pitch()
			.clamp(pose.forward.pitch() - lead, pose.forward.pitch() + lead);
		let sigil = Sigil {
			lights: vec![SigilLight { yaw: offset, pitch }],
			radius: radians(PRACTICE_REACH_DEGREES) * self.difficulty.reach(),
			hold_seconds: PRACTICE_HOLD_SECONDS,
			fray_seconds: None,
		};

		Some(PracticeCue {
			heading: ahead,
			position,
			direction,
			sigil,
			plan: sim.plan().clone(),
			stone,
			room_frame,
		})
	}

	fn practice_direction(&self, cue: &PracticeCue) -> Vec3 {
		let eye = cue
			.room_frame
			.map_or(Vec3::ZERO, |frame| self.arena.eye_in_room(frame));
		cue.position - eye
	}

	fn unseen_practice_place(&self) -> Option<Vec3> {
		let direction = self.practice_direction(self.practice.as_ref()?);
		(!self.sees_place(direction)).then_some(direction)
	}

	/// Whether a practice's stray place is comfortably inside the screen,
	/// rather than at the edge where the creature would be half seen.
	fn sees_place(&self, direction: Vec3) -> bool {
		let lens = self.lens();
		let across = lens.width * VIEW_EDGE_MARGIN;
		let down = lens.height * VIEW_EDGE_MARGIN;

		lens.place(direction).is_some_and(|(x, y)| {
			(across..=lens.width - across).contains(&x) && (down..=lens.height - down).contains(&y)
		})
	}

	/// The seeded sigil, turned so that it starts on the light nearest the
	/// height the phone is held at, among the starts that keep its shape.
	///
	/// A sigil's lights hang in a band: over the floor for a walker, about
	/// head height for a flier. A phone held level looks over the top of a
	/// ground band, so starting on its lowest light would put the first
	/// target under the picture. The shape still has every one of its
	/// lights, in the same order round its row, and crosses itself as many
	/// times; only which light comes first changes.
	fn started_in_view(&self, sigil: Sigil, pose: ArPose) -> Sigil {
		let lens = self.lens();
		let across = lens.width * VIEW_EDGE_MARGIN;
		let down = lens.height * VIEW_EDGE_MARGIN;
		let seen = |direction: Vec3| {
			lens.place(direction).is_some_and(|(x, y)| {
				(across..=lens.width - across).contains(&x)
					&& (down..=lens.height - down).contains(&y)
			})
		};
		let shape = sigil.crossings();
		let mut best: Option<(f64, f64, Sigil)> = None;

		for start in 0..sigil.lights.len() {
			let mut lights = sigil.lights.clone();
			lights.rotate_left(start);
			let candidate = Sigil {
				lights,
				..sigil.clone()
			};

			// A start that would make the sigil easier or harder than its
			// rarity asks is not one of its own.
			if candidate.crossings() != shape {
				continue;
			}
			let first = candidate.lights[0];
			let pitch = first.pitch;

			if !seen(Vec3::from_angles(pose.forward.yaw(), pitch)) {
				continue;
			}
			let distance = (pitch - pose.forward.pitch()).abs();
			// Where two lights are as good to start on, the one nearest the
			// middle of the row keeps the arc the husk may keep to centred
			// on where the phone points.
			let score = (distance, first.yaw.abs());

			if best
				.as_ref()
				.is_none_or(|(nearest, middle, _)| score < (*nearest, *middle))
			{
				best = Some((score.0, score.1, candidate));
			}
		}

		best.map_or(sigil, |(_, _, candidate)| candidate)
	}

	/// Hangs the sigil around the first pose of the source in use, with its
	/// first light where the reaper faces. The whole shape stays around the
	/// player: turning to find the first light is never a turn to somewhere
	/// they were not looking. A practice has one light, hung on the stray's
	/// own first place, and waits until that place is in view.
	fn hang_sigil(&mut self) -> bool {
		let (pose, follows) = {
			let live = self.shared.live.borrow();
			(live.ready_pose(), live.follows_device())
		};
		let Some(pose) = pose else {
			return false;
		};

		if self.brief.is_practice() {
			return self.hang_practice(pose, follows);
		}

		let sigil = self.started_in_view(self.sigil(), pose);
		let first = sigil.lights.first().map_or(0.0, |light| light.yaw);
		let trace = SigilTrace::new(sigil, wrap_angle(pose.forward.yaw() - first));
		let terrain = if self.graveyard_allowed() {
			Some(VirtualRoom::for_plan(&self.plan_of(&trace)))
		} else {
			None
		};

		self.sigil_on_drag = !follows;
		self.terrain = terrain;
		self.stage = Stage::Tracing(trace);
		true
	}

	/// Hangs the light once the actual spawn projects inside the picture.
	fn hang_practice(&mut self, pose: ArPose, follows: bool) -> bool {
		let Some(cue) = self.practice_cue(pose) else {
			return false;
		};

		if !self.sees_place(cue.direction) {
			self.practice = Some(cue);
			return false;
		}

		// Orientation can arrive before the camera's first picture. Freezing
		// the cue on the unscanned plan would keep the stray out of the room
		// the phone is about to read, so a ground practice on a live camera
		// waits a bounded moment for that first picture. Once a cue is
		// admitted, it stays where it was put.
		if self.waiting_for_camera_room() {
			self.practice = Some(cue);
			return false;
		}

		self.admit_practice(cue, follows);
		true
	}

	fn admit_practice(&mut self, cue: PracticeCue, follows: bool) {
		self.sigil_on_drag = !follows;
		self.stage = Stage::Tracing(SigilTrace::new(cue.sigil.clone(), cue.plan.centre()));
		self.practice = Some(cue);
	}

	/// A cold device can correct a level first pose while the light is
	/// already filling. Give it one early rehang if the old spawn is lost.
	fn rehang_practice(&mut self, pose: ArPose) -> bool {
		let (caught, seconds) = match &self.stage {
			Stage::Tracing(trace) => (trace.caught(), trace.seconds()),
			_ => return false,
		};
		let Some(old) = self.practice.as_ref() else {
			return false;
		};
		if self.practice_rehung
			|| caught != 0
			|| seconds >= PRACTICE_REHANG_SECONDS
			|| !self.shared.live.borrow().follows_device()
		{
			return false;
		}

		let yaw_change = wrap_angle(pose.forward.yaw() - old.heading).abs();
		let lost_place = !self.sees_place(self.practice_direction(old));
		if !self.sigil_on_drag && (yaw_change < radians(PRACTICE_REHANG_DEGREES) || !lost_place) {
			return false;
		}

		let Some(cue) = self
			.practice_cue(pose)
			.filter(|cue| self.sees_place(cue.direction))
		else {
			return false;
		};
		self.admit_practice(cue, true);
		self.practice_rehung = true;
		true
	}

	/// Starts the fight inside `plan`. The room stops being read; what it
	/// showed stays, to hide the husk behind.
	fn engage(&mut self, mut plan: HuntPlan) {
		// Nothing pressed while the sigil was traced may fire the first shot
		// or hold ORB into the fight.
		self.shared.controls.borrow_mut().release();
		#[cfg(any(debug_assertions, test))]
		{
			self.drawn_scan = None;
		}
		// Read before the room is taken: a practice's plan may already
		// carry a grid the camera read.
		let graveyard = self.graveyard_allowed();
		let mut terrain = None;
		let (sim, room_frame) = if self.practice.is_some() || self.practice_drag.is_some() {
			// A real room that arrived after the practice light was hung
			// replaces the stone it was drawn on. The cue's direction still
			// points at the stray, which now stands in the room in view.
			let stone = self
				.practice
				.as_ref()
				.map_or(self.practice_drag.is_some(), |cue| cue.stone);
			if stone && !graveyard {
				plan.room = None;
			}
			self.shared.grid.borrow_mut().take();
			let sim = self.sim(plan);
			if let Some(sim) = sim.as_ref()
				&& graveyard
				&& sim.plan().room.is_some()
			{
				terrain = Some(VirtualRoom::for_plan(sim.plan()));
			}
			(sim, self.practice.as_ref().and_then(|cue| cue.room_frame))
		} else {
			if plan.room.is_none() {
				plan.room = self.room_grid();
			}
			if plan.room.is_none() && graveyard {
				let room = VirtualRoom::for_plan(&plan);
				room.attach(&mut plan);
				terrain = Some(room);
			}
			let without_room = HuntPlan {
				room: None,
				..plan.clone()
			};
			let checked = self.sim(plan.clone()).or_else(|| {
				terrain = None;
				self.sim(without_room)
			});
			let sim = checked.or_else(|| {
				terrain = None;
				self.sim(HuntPlan::OPEN)
			});
			(sim, self.shared.room_frame.get())
		};
		let Some(sim) = sim else {
			self.terrain = None;
			return;
		};
		self.terrain = terrain;
		#[cfg(any(debug_assertions, test))]
		{
			self.overlay = sim
				.plan()
				.room
				.clone()
				.filter(|_| crate::config::BuildFlags::current().room_overlay)
				.map(|grid| RoomOverlay::new(grid, self.brief.nft.collection.vessel()));
		}
		self.shared.survey.borrow_mut().take();
		// The room's pictures were charted in the frame of the first one. The
		// fight is drawn there too, so the husk and the furniture it hides
		// behind stay in one room.
		if let Some(frame) = room_frame {
			self.arena.ground_in_room(frame);
		}
		let controller = if self.autoplay {
			HuntController::autoplay(Fight::Hunt(sim))
		} else {
			HuntController::new(Fight::Hunt(sim))
		};
		self.arena
			.engage(controller, self.brief.loadout.weapon.kind);
		self.stage = Stage::Fighting;
		self.banner = Some((
			Banner {
				text: words().scan_found().to_owned(),
				strike: false,
			},
			self.seconds,
		));
		platform::thud();
	}

	/// The room as read cell by cell, for a husk that walks, once it has
	/// taken in a picture. The room stops being read.
	fn room_grid(&self) -> Option<RoomGrid> {
		let grid = self.shared.grid.borrow_mut().take()?;
		(grid.frames() > 0).then(|| grid.finish())
	}

	/// The plan the traced sigil and the room read so far come to.
	fn plan_of(&self, trace: &SigilTrace) -> HuntPlan {
		if let Some(practice) = &self.practice {
			return practice.plan.clone();
		}
		let survey = self.shared.survey.borrow();

		sigil_plan(
			trace,
			survey.as_ref().filter(|survey| survey.pictures() > 0),
		)
	}

	fn can_skip(&self) -> bool {
		// The camera may take seconds to chart its first room, so the way in
		// is offered from the first frame of that wait rather than after
		// ten seconds of pointing at a light that is not there yet.
		if self.waiting_for_camera_room() {
			return true;
		}
		match &self.stage {
			Stage::Aligning | Stage::Tracing(_) if self.brief.is_practice() => {
				self.acquiring_for > SKIP_AFTER
			}
			Stage::Tracing(trace) => trace.seconds() > SKIP_AFTER,
			_ => false,
		}
	}

	fn skip(&mut self) {
		if !self.can_skip() {
			return;
		}

		if self.brief.is_practice() {
			self.skip_practice();
		} else if let Stage::Tracing(trace) = &self.stage {
			let plan = self.plan_of(trace);
			self.engage(plan);
		}
	}

	fn skip_practice(&mut self) {
		if self.shared.live.borrow().world_tracking() != Some(false) {
			let cue = self.practice.take();
			let cue = cue.filter(|cue| self.sees_place(self.practice_direction(cue)));
			let cue = cue.or_else(|| {
				self.practice_cue(self.view_pose())
					.filter(|cue| self.sees_place(cue.direction))
			});
			self.practice = cue;
			if let Some(cue) = &self.practice {
				self.engage(cue.plan.clone());
				return;
			}
		}

		let half_width = radians(PRACTICE_HALF_WIDTH_DEGREES);
		let mut plan = HuntPlan::between(-half_width, half_width);
		if self.graveyard_allowed() {
			VirtualRoom::for_plan(&plan).attach(&mut plan);
		}
		let Some(sim) = self.sim(plan) else {
			return;
		};

		// A frozen or vertical viewer can never bring a room spawn into view.
		// Start the drawn practice looking at the actual spawn with drag controls.
		let pose = ArPose::looking(sim.pose().position, 0.0);
		self.practice = None;
		self.practice_drag = Some(LivePose::drag_from(pose));
		self.arena.draw_without_room();
		self.arena.aim(&pose);
		self.engage(sim.plan().clone());
	}

	/// Follows the session's own view. A camera's backdrop is only wanted
	/// while a session actually has its picture: a native host draws a scene
	/// that asks for one behind the page when no frame arrives, which hides
	/// the husk while the HUD and the drawn room stay visible. A headset's
	/// own tracked room still draws from the platform's eye without asking
	/// for a camera picture. A practice that left the room for a drag keeps
	/// its own picture too.
	fn follow_platform_view(&mut self) {
		let active = self.shared.active.get();
		let camera_picture =
			active && self.practice_drag.is_none() && self.shared.live.borrow().camera;
		let platform_view = {
			let live = self.shared.live.borrow();
			active
				&& self.practice_drag.is_none()
				&& (live.camera
					|| live.presentation().is_headset()
					|| live.world_tracking().is_some())
		};
		self.arena.set_platform_view(platform_view);
		self.arena.set_camera_picture(camera_picture);
	}

	/// Moves the view on by `delta`: the platform's pose, the arena's lens
	/// and eye, and a practice's own drag.
	fn advance_view(&mut self, delta: f64) {
		let mut live = self.shared.live.borrow_mut();
		live.advance(delta);

		if let Some(drag) = &mut self.practice_drag {
			drag.advance(delta);
		} else {
			if let Some(fov) = live.fov {
				self.arena.fov = fov;
			}
			if let Some(position) = live.position {
				if live.world_tracking() == Some(true) {
					self.arena.anchor_world(position);
				} else {
					self.arena.anchor(position);
				}
			}
		}
	}

	fn tick(&mut self, delta: f64) -> Option<camera::Query> {
		#[cfg(test)]
		let size = self.size_override.unwrap_or_else(platform::viewport);
		#[cfg(not(test))]
		let size = platform::viewport();
		self.size = size;
		self.arena.aspect = self.size.0 / self.size.1;
		self.arena.height = self.size.1;
		self.seconds += delta;
		let camera_query = self.poll_camera();
		self.follow_platform_view();
		self.advance_view(delta);
		let live_pose = self.view_pose();
		// A hand-drawn room is read one picture a frame, through the same
		// survey pass the camera's own pictures take. Reading the ten at once
		// in `start_hunt` exhausted the Wasm guest's fuel on a phone. The
		// tick that takes the tenth only reads; the next fights in the room
		// it charted when the hunt plays itself, or hangs the sigil there as
		// any other hunt does.
		#[cfg(any(debug_assertions, test))]
		{
			if self.read_drawn_picture() {
				return camera_query;
			}
			if self.autoplay && self.stage == Stage::Aligning && self.room.is_some() {
				let plan = self
					.shared
					.survey
					.borrow()
					.as_ref()
					.map_or(HuntPlan::OPEN, |survey| {
						survey.plan_within(0.0, AUTOPLAY_ARC)
					});

				self.engage(plan);
				self.redraw_if_changed(delta);
				return camera_query;
			}
		}
		let practice = self.brief.is_practice();
		if self.stage == Stage::Aligning || practice && matches!(self.stage, Stage::Tracing(_)) {
			self.acquiring_for += delta;
		}
		if self.waiting_for_camera_room() {
			self.acquiring_grid_for += delta;
		}
		let mut hung = false;
		if self.stage == Stage::Aligning {
			let waiting = self.shared.live.borrow().sensor() == Sensor::Waiting;

			if waiting && self.acquiring_for >= wait_for_platform(practice) {
				// The platform has had its say and said nothing: the drag is
				// the source in use, and the player is told so.
				self.shared.live.borrow_mut().no_sensor();
			}

			hung = self.hang_sigil();
		}
		if !hung && practice {
			hung = self.rehang_practice(live_pose);
		} else if !hung && self.sigil_on_drag {
			// The platform answered after the drag had to stand in. Nothing
			// has caught yet, so the first light is hung again where the
			// player now faces; after the first catch the lights stay fixed.
			let untouched = match &self.stage {
				Stage::Tracing(trace) => trace.caught() == 0 && trace.fill() == 0.0,
				_ => false,
			};
			let follows = self.shared.live.borrow().follows_device();

			if untouched && follows {
				hung = self.hang_sigil();
			}
		}
		let mut closed = None;
		let practice_blocked = practice
			&& (self.unseen_practice_place().is_some()
				|| self.shared.live.borrow().world_tracking() == Some(false));
		if !hung && let Stage::Tracing(trace) = &mut self.stage {
			// Aim away from the light to drain its hold while the actual
			// spawn is out of view or the world pose has gone stale.
			let aim = if practice_blocked {
				-trace.direction_of(trace.caught())
			} else {
				live_pose.forward
			};
			for event in trace.advance(aim, live_pose.turn_speed, delta) {
				match event {
					SigilEvent::LightCaught(_) => platform::thud(),
					SigilEvent::LightLost(_) => platform::tap(),
					SigilEvent::SigilClosed => closed = Some(trace.clone()),
				}
			}
			if let Some(game) = self.audio {
				game.shape(crate::sound::sigil_mix(trace));
			}
		}
		match self.stage {
			Stage::Briefing | Stage::Aligning | Stage::Tracing(_) => {
				self.arena.idle(delta, live_pose);
			}
			Stage::Fighting => self.fight(delta, live_pose),
			Stage::Finished => {}
		}
		if let Some(trace) = closed {
			let plan = self.plan_of(&trace);
			self.engage(plan);
		}
		if self
			.banner
			.as_ref()
			.is_some_and(|(_, since)| self.seconds - since > BANNER_SECONDS)
		{
			self.banner = None;
		}
		self.update_headset(live_pose);
		self.redraw_if_changed(delta);
		camera_query
	}

	/// Draws the screen again when something changed, once a display frame up
	/// to [`REDRAW_SECONDS`]. The fingerprint is not computed until a drawing
	/// is due. A drawing spends one interval of credit, and a frame that took
	/// longer leaves the rest toward the next one, so jitter around 120 Hz
	/// does not halve the drawings. A change made while nothing is due is
	/// drawn on the first frame that is, because its fingerprint still
	/// differs.
	fn redraw_if_changed(&mut self, delta: f64) {
		self.redraw_credit = (self.redraw_credit + delta.max(0.0)).min(REDRAW_SECONDS * 2.0);
		if self.redraw_credit + 1e-6 < REDRAW_SECONDS {
			return;
		}
		let fingerprint = self.fingerprint();
		if fingerprint == self.fingerprint {
			return;
		}
		self.fingerprint = fingerprint;
		self.redraw_credit = (self.redraw_credit - REDRAW_SECONDS).min(REDRAW_SECONDS);
		self.drawn.update(|drawn| *drawn += 1);
	}

	/// Puts the headset's marks and virtual stone in the scene. A panel's
	/// HUD is not drawn in an immersive session, so the sigil's next light,
	/// the aim and the capture ring have to stand in the room itself. The
	/// stone is only for virtual reality: passthrough and a camera picture
	/// already show a real room, and invented furniture there would stand
	/// through it.
	fn update_headset(&mut self, live_pose: ArPose) {
		let presentation = self.shared.live.borrow().presentation();

		if !presentation.is_headset() {
			if let Some(cues) = self.headset_cues.as_mut() {
				cues.hide(self.arena.scene.ops());
			}
			if let Some(ground) = self.headset_ground.as_mut() {
				ground.clear(self.arena.scene.ops());
			}
			return;
		}

		let origin = self.arena.rig.origin();
		let eye = self.arena.eye();
		let pose = self.arena.pose(live_pose);
		let frame = headset::Frame {
			origin,
			eye,
			pose: &pose,
			visible: crate::platform::visible(),
		};
		// A practice's light is hung on the stray's actual place, which is
		// the trace's own centre only once it has been admitted.
		let sigil_direction = match &self.stage {
			Stage::Tracing(trace) => {
				let practice = self
					.practice
					.as_ref()
					.map(|cue| self.practice_direction(cue).normalized());

				practice.unwrap_or_else(|| trace.direction_of(trace.caught()))
			}
			_ => Vec3::FORWARD,
		};

		if self.headset_cues.is_none() {
			self.headset_cues = Some(headset::Cues::spawn(
				self.arena.scene.ops(),
				self.arena.spot,
			));
		}
		if let Some(cues) = self.headset_cues.as_mut() {
			match &self.stage {
				Stage::Tracing(trace) => {
					cues.sigil(
						self.arena.scene.ops(),
						&frame,
						sigil_direction,
						trace.fill(),
						trace.is_closed(),
					);
				}
				Stage::Fighting => {
					if let Some(controller) = &self.arena.controller {
						cues.fight(
							self.arena.scene.ops(),
							&frame,
							controller.sim(),
							controller.pause_status() != PauseStatus::Playing,
						);
					} else {
						cues.hide(self.arena.scene.ops());
					}
				}
				Stage::Briefing | Stage::Aligning | Stage::Finished => {
					cues.hide(self.arena.scene.ops());
				}
			}
		}

		if presentation.draws_furniture() {
			if let Some(room) = &self.terrain {
				let ground = self
					.headset_ground
					.get_or_insert_with(headset::Terrain::new);

				ground.sync(self.arena.scene.ops(), room.grid(), origin);
			} else if let Some(ground) = self.headset_ground.as_mut() {
				ground.clear(self.arena.scene.ops());
			}
		} else if let Some(ground) = self.headset_ground.as_mut() {
			ground.clear(self.arena.scene.ops());
		}
		self.arena.scene.flush();
	}

	fn fight(&mut self, delta: f64, live_pose: reapers_world::ArPose) {
		// A phone has no press over a scene to hear: a finger resting on the
		// screen is the hold. The browser hears ORB itself, through the
		// view's gestures. A headset has neither: its trigger is a press and
		// its squeeze is the hold, both already made safe against a lost
		// controller, and both aimed with the head.
		if let Some(controller) = self.arena.controller.as_mut()
			&& !controller.plays_itself()
		{
			let presentation = self.shared.live.borrow().presentation();

			if presentation.is_headset() {
				let (pressed, held) = {
					let mut controls = self.shared.controls.borrow_mut();

					(controls.take_press(), controls.squeeze())
				};

				if pressed {
					controller.press();
				}
				controller.hold_orb(held);
			} else if !crate::render::pointer::follows_fingers() {
				let holding = self.shared.live.borrow().holding;

				controller.hold_orb(holding);
			}
		}
		let world = if self.practice_drag.is_some() {
			None
		} else {
			self.shared.live.borrow().world_tracking()
		};
		let events = self.arena.advance(delta, live_pose, world);
		let mut learned = false;
		for (_, event) in &events {
			knock_for(event);
			if let Some(banner) = banner_for(words(), event) {
				self.banner = Some((banner, self.seconds));
			}
			if let Some(teacher) = self.teacher.as_mut() {
				learned |= teacher.hear(event);
			}
		}
		if learned {
			self.remember();
		}
		let Some(controller) = self.arena.controller.as_ref() else {
			return;
		};
		if let Some(arms) = self.arena.viewmodel() {
			crate::seams::viewmodel_show(&arms);
		}
		if let Some(game) = self.audio {
			game.shape(crate::sound::hunt_mix(controller.sim()));
		}
		if !controller.sim().is_over() {
			return;
		}
		// The quiet after the reap is part of the hunt: the books hear of it
		// once the husk has come apart.
		self.over_for += delta;
		if self.arena.gone() || self.over_for > LINGER_SECONDS {
			let Some(outcome) = controller.sim().outcome() else {
				return;
			};
			let log = controller.log();
			self.stage = Stage::Finished;
			self.shared.done.set(true);
			(self.on_finished)(log, outcome);
		}
	}

	/// A cheap summary of what is actually visible on screen (2D overlay + HUD),
	/// avoiding full-tree DOM rebuilds on ticks where only 3D scene transforms changed.
	fn fingerprint(&self) -> u64 {
		use std::hash::Hash;
		use std::hash::Hasher;
		let mut hasher = std::collections::hash_map::DefaultHasher::new();
		let lens = self.lens();
		let pose = lens.pose;
		let quantum = |value: f64| (value * 500.0).round() as i64;
		let coarse = |value: f64| (value * 40.0).round() as i64;
		(
			quantum(pose.forward.x),
			quantum(pose.forward.y),
			quantum(pose.forward.z),
			quantum(pose.up.x),
			quantum(lens.fov),
		)
			.hash(&mut hasher);
		std::mem::discriminant(&self.stage).hash(&mut hasher);
		// The practice panel must be drawn again when the candidate moves.
		let practice_direction = self.practice.as_ref().map(|cue| {
			let direction = self.practice_direction(cue).normalized();
			[direction.x, direction.y, direction.z].map(quantum)
		});
		practice_direction.hash(&mut hasher);
		self.can_skip().hash(&mut hasher);
		self.waiting_for_camera_room().hash(&mut hasher);
		self.unseen_practice_place().is_some().hash(&mut hasher);
		if let Stage::Tracing(trace) = &self.stage {
			(trace.caught(), quantum(trace.fill())).hash(&mut hasher);
		}
		if let Some(controller) = &self.arena.controller {
			let sim = controller.sim();
			let husk = sim.pose();
			let open_mask = (0..sim.vessel().seals().len()).fold(0_u16, |mask, index| {
				mask | (u16::from(sim.seal_open(index)) << index)
			});
			(
				std::mem::discriminant(&controller.pause_status()),
				std::mem::discriminant(&sim.phase()),
				std::mem::discriminant(&sim.ring()),
				sim.ward().round() as i64,
				sim.resolve(),
				sim.soul().floor() as i64,
				controller.slot(),
				sim.rounds(),
				sim.reloading(),
				sim.reload_jammed(),
				sim.in_active_reload(),
			)
				.hash(&mut hasher);
			(
				sim.draw_ticks_left() > 0,
				sim.cooldown_ticks() > 0,
				sim.dive_charges(),
				sim.art_charges(),
				sim.orb_block().map(|b| std::mem::discriminant(&b)),
				controller.orb_held(),
				sim.husk_hidden(),
				open_mask,
				coarse(husk.position.x),
				coarse(husk.position.y),
				coarse(husk.position.z),
				(self.arena.wound * 20.0).round() as i64,
			)
				.hash(&mut hasher);
			if sim.reloading() {
				coarse(sim.reload_progress()).hash(&mut hasher);
			}
			if sim.diving() {
				coarse(sim.dive_progress()).hash(&mut hasher);
			}
			if sim.phase() == reapers_rules::HuntPhase::Windup
				|| sim.phase() == reapers_rules::HuntPhase::Shriek
			{
				coarse(sim.shriek_progress()).hash(&mut hasher);
			}
			if let Some(orb) = sim.orb() {
				(
					std::mem::discriminant(&orb.stage),
					orb.pulses,
					orb.ticks / 2,
				)
					.hash(&mut hasher);
			}
			if let Some(teacher) = &self.teacher {
				teacher
					.prompt(sim)
					.map(|p| std::mem::discriminant(&p))
					.hash(&mut hasher);
			}
		}
		let eye = self.arena.eye();
		(quantum(eye.x), quantum(eye.y), quantum(eye.z)).hash(&mut hasher);
		// The room's picture and the camera's question change what is drawn
		// without moving the phone: the picture replaces the drawn room, and each
		// step of the question is its own panel.
		let live = self.shared.live.borrow();
		live.camera.hash(&mut hasher);
		live.presentation().hash(&mut hasher);
		live.world_tracking().hash(&mut hasher);
		std::mem::discriminant(&self.camera.stage()).hash(&mut hasher);
		self.banner
			.as_ref()
			.map(|(banner, _)| banner.text.as_str())
			.hash(&mut hasher);
		hasher.finish()
	}

	fn gesture(&mut self, gesture: Gesture) {
		// Three view-heights of drag turn the view through its own field of
		// view: the Flutter `_LookAround`. On Android the scene's own layout
		// units are two thirds of the screen's, so its drag arrives that much
		// shorter and is scaled back before it turns the view.
		let per_unit = self.arena.fov / self.size.1 * 3.0 * crate::render::scene_drag_scale();
		let mut live = self.shared.live.borrow_mut();
		let look = self.practice_drag.as_mut().unwrap_or(&mut live);
		super::controls::steer(gesture, look, per_unit, self.arena.controller.as_mut());
	}
}

/// Keeps `hunt` ticking while it is on screen: from this render until the
/// one that replaces it, or the screen goes.
fn mount(hunt: &Rc<RefCell<HuntState>>) {
	let mut state = hunt.borrow_mut();
	state.mounted += 1;
	if !state.ticking {
		state.ticking = true;
		let ticking = Rc::downgrade(hunt);
		crate::render::ticker::every_frame(move |delta| {
			let Some(hunt) = ticking.upgrade() else {
				return false;
			};
			let mut state = hunt.borrow_mut();
			if state.mounted == 0 || state.stage == Stage::Finished {
				state.ticking = false;
				// The hunt is no longer on screen: no camera answer may start
				// it now, even if the state is looked at again.
				state.retire();
				return false;
			}
			let query = state.tick(delta);
			drop(state);
			camera::dispatch(&hunt, query, HuntState::camera_answered);
			true
		});
		let listener = Rc::downgrade(hunt);
		on_gesture(state.arena.scene.id(), move |gesture| {
			if let Some(hunt) = listener.upgrade() {
				hunt.borrow_mut().gesture(gesture);
			}
		});
	}
	drop(state);
	let unmount = send_wrapper::SendWrapper::new(Rc::downgrade(hunt));
	leptoskit::reactive::owner::on_cleanup(move || {
		if let Some(hunt) = unmount.take().upgrade() {
			let mut hunt = hunt.borrow_mut();
			hunt.mounted = hunt.mounted.saturating_sub(1);
		}
	});
}

/// The hunt for `props`, kept from render to render.
fn hunt_for(props: &HuntViewProps) -> Rc<RefCell<HuntState>> {
	if let Some(hunt) = current() {
		let same = {
			let state = hunt.borrow();
			// A retired hunt is never picked up again: its ticker stopped,
			// the platform was let go, and any camera answer still in flight
			// was dropped. A screen that comes back to the same brief starts
			// a fresh hunt instead of one that can no longer be answered.
			state.brief == props.brief && state.stage != Stage::Finished && !state.shared.done.get()
		};
		if same {
			let mut state = hunt.borrow_mut();
			// The difficulty may change at the threshold.
			if state.stage == Stage::Briefing {
				state.difficulty = props.difficulty;
			}
			state.on_finished = props.on_finished.clone();
			drop(state);
			return hunt;
		}
		hunt.borrow_mut().retire();
	}
	let hunt = Rc::new(RefCell::new(HuntState::new(props)));
	CURRENT.with_borrow_mut(|current| *current = Some(hunt.clone()));
	hunt
}

/// The room behind a hunt's marks. A real room the platform shows or reads
/// is never drawn over; only a drawn room by hand prints on top of it. The
/// developer's grid is not part of it: it is drawn in its own layers, so a
/// room of a thousand marks never grows the room's props past the native
/// guest's per-node limit.
fn room_sketch(state: &HuntState, lens: &Lens, real_room: bool) -> Sketch {
	let mut sketch = Sketch::default();
	if !real_room {
		room(&mut sketch, lens);
		if let Some(terrain) = state.graveyard() {
			terrain.draw(&mut sketch, lens);
		}
	}
	#[cfg(any(debug_assertions, test))]
	if let Some(room) = &state.room {
		crate::dev::drawn_room::draw(&mut sketch, lens, room);
	}
	sketch
}

/// The hunt: the threshold, then the sigil and the fight over the room.
pub fn hunt_view(props: &HuntViewProps) -> Element {
	let hunt = hunt_for(props);
	mount(&hunt);
	let words = use_l10n();
	let state = hunt.borrow();
	// Drawn again whenever the hunt says something changed.
	let _ = state.drawn.get();
	let lens = state.lens();
	// Where the platform shows a real room behind the scene, through a
	// camera's picture or a headset's passthrough, it shows through: none is
	// drawn, and nothing opaque under the scene.
	let real_room = state.practice_drag.is_none() && state.shared.live.borrow().sees_real_room();
	let sketch = room_sketch(&state, &lens, real_room);
	let mut root = View()
		.class(frame_class(real_room))
		.test_id("hunt-view")
		.child(sketch.into_view(state.size.0, state.size.1));
	// The developer's room overlay is drawn in its own layers, over the
	// room and under the husk, so no one node carries a whole dense room.
	#[cfg(any(debug_assertions, test))]
	if state.stage == Stage::Fighting
		&& let Some(overlay) = &state.overlay
	{
		root = root.children(
			overlay
				.layers(&lens)
				.into_iter()
				.map(|layer| layer.into_view(state.size.0, state.size.1)),
		);
	}
	root = root.child(
		Scene3d(state.arena.scene.id())
			.class(crate::render::scene_class())
			.aria_hidden(true),
	);
	if state.stage == Stage::Fighting {
		if let Some(controller) = &state.arena.controller {
			root = root.child(husk_ring(&lens, controller.sim()));
		}
		// The reaper's own arms, over the room and under the marks and the
		// thumbs' controls.
		if let Some(arms) = state.arena.viewmodel() {
			root = root.child(viewmodel_view(&arms));
		}
	}
	let mut marks = state
		.arena
		.room_marks(&lens, state.shared.live.borrow().position);
	match &state.stage {
		Stage::Tracing(trace) => {
			if let Some(direction) = state.unseen_practice_place() {
				sigil(&mut marks, &lens, &place_trace(direction), state.arena.spot);
			} else {
				sigil(&mut marks, &lens, trace, state.arena.spot);
			}
		}
		Stage::Fighting => {
			if let Some(controller) = &state.arena.controller {
				fight(
					&mut marks,
					&lens,
					controller.sim(),
					state.arena.spot,
					state.arena.wound,
					state.brief.loadout.reaper_class.perk() == ClassPerk::Measure,
					controller.pause_status() != PauseStatus::Playing,
				);
			}
		}
		Stage::Aligning => state.guide(&mut marks, &lens),
		Stage::Briefing | Stage::Finished => {}
	}
	// A light can project into the instruction panel. Keep the tracing
	// targets above it so the very thing the player must find stays visible.
	// Combat marks stay below the weapon controls.
	if let Stage::Tracing(trace) = &state.stage {
		let audio = state.audio;
		return root
			.child(scan(&state, trace))
			.child(marks.into_view(state.size.0, state.size.1))
			.child(scan_leave(&*words, audio))
			.children(scan_skip(&state));
	}
	if !marks.is_empty() {
		root = root.child(marks.into_view(state.size.0, state.size.1));
	}
	if state.stage == Stage::Fighting && state.arena.viewmodel().is_some() {
		// The marks of the reaper's blows, printed over the room's: the seam
		// prints them every frame the display draws.
		root = root.child(viewmodel_marks());
	}
	match &state.stage {
		// The camera's question stands in the blade's way: until it is
		// answered, the briefing's own button is not the next press.
		Stage::Briefing if state.camera.blocks() => {
			root.child(camera::panel(
				&*words,
				&state.camera,
				"hunt",
				&camera::Actions::new(
					camera_allow,
					camera_settings,
					camera_check,
					camera_without,
					camera_back,
				),
			))
		}
		Stage::Briefing => root.child(briefing(&state, props)),
		Stage::Aligning => root.child(aligning(&state)),
		Stage::Tracing(trace) => root.child(scan(&state, trace)),
		Stage::Fighting => root.child(fighting(&state)),
		Stage::Finished => root,
	}
	.children(scan_skip(&state))
}

/// The way out of a hunt that is still being traced, over its marks.
fn scan_leave(words: &dyn Messages, audio: Option<crate::state::Game>) -> Element {
	View().class("absolute left-5 top-0 pt-safe").child(
		View()
			.class("pt-5")
			.child(leave_button(words, move || retreat(audio))),
	)
}

/// Asks the OS once more, on the player's own press.
fn camera_allow() {
	with_hunt_camera(|hunt| hunt.ask_camera(camera::Question::Request));
}

/// Looks at the OS without asking anything of the player.
fn camera_check() {
	with_hunt_camera(|hunt| hunt.ask_camera(camera::Question::Status));
}

/// Opens the phone's settings, then watches for a permission change.
fn camera_settings() {
	let Some(hunt) = current() else {
		return;
	};
	camera::launch_settings(&hunt, |state, opened| {
		if !state.shared.done.get() {
			state
				.camera
				.settings_result(opened, camera::clock(state.seconds));
			state.drawn.update(|drawn| *drawn += 1);
		}
	});
}

fn camera_without() {
	with_hunt(HuntState::without_camera);
}

fn camera_back() {
	// `retreat` tears the hunt down through `clear`, which borrows the state
	// again: the audio is copied out first.
	let audio = current().and_then(|hunt| hunt.borrow().audio);
	retreat(audio);
}

fn fighting(state: &HuntState) -> Element {
	let words = use_l10n();
	let Some(controller) = &state.arena.controller else {
		return View();
	};
	let pose = state.arena.pose(state.view_pose());
	let pause = pause_words(&*words, controller.pause_status());
	let lesson = state
		.teacher
		.as_ref()
		.and_then(|teacher| teacher.prompt(controller.sim()));
	let shown = status(
		&*words,
		&state.brief.title(&*words),
		controller.sim(),
		&Telling {
			turn_speed: pose.turn_speed,
			follows_device: state.practice_drag.is_none()
				&& state.shared.live.borrow().tracking() != Tracking::Drag,
			aim: pose.forward,
			banner: state.banner.as_ref().map(|(banner, _)| banner.clone()),
			lesson,
			pause,
			afterword: "",
		},
	);
	let audio = state.audio;
	let mut screen = View().class("absolute inset-0").child(status_view(
		&*words,
		&shown,
		None,
		Some(Box::new(move || retreat(audio))),
	));
	if pause.is_none() {
		let thumbs = super::controls::Thumbs {
			sim: controller.sim(),
			slot: controller.slot(),
			carried: std::array::from_fn(|slot| controller.carries(slot)),
			weapon: state.brief.loadout.weapon.kind,
			spot: state.arena.spot,
			aim: pose.forward,
			orb_held: controller.orb_held(),
			touchable: !controller.plays_itself(),
			on_fire: fire,
			on_orb: toggle_orb,
			on_slot: select_slot,
		};
		screen = screen.child(super::controls::controls(&*words, &thumbs));
	}
	screen
}

fn pause_words(words: &dyn Messages, pause: PauseStatus) -> Option<&'static str> {
	match pause {
		PauseStatus::Playing => None,
		PauseStatus::Tracking => Some(words.hunt_tracking_pause()),
		PauseStatus::ReturnToStance => Some(words.hunt_stance_pause()),
		PauseStatus::ResumeHeldOrb => Some(words.hunt_orb_resume()),
	}
}

/// Presses FIRE once for the fight on screen.
fn fire() {
	with_hunt(|hunt| {
		if let Some(controller) = hunt.arena.controller.as_mut() {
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
	with_hunt(|hunt| {
		if let Some(controller) = hunt.arena.controller.as_mut() {
			let held = controller.orb_held();
			controller.hold_orb(!held);
		}
	});
}

/// Draws the weapon in `slot`.
fn select_slot(slot: usize) {
	platform::tap();
	with_hunt(|hunt| {
		if let Some(controller) = hunt.arena.controller.as_mut() {
			controller.select(slot);
		}
	});
}

fn scan(state: &HuntState, trace: &SigilTrace) -> Element {
	let words = use_l10n();
	let practice = state.brief.is_practice();
	let guidance = scan_line(&*words, state, trace);
	// The way out stands over the sigil, at this slip's left.
	let mut column = View().class("flex-1 min-w-0 gap-1").child(
		View()
			.class("flex-row items-center gap-2")
			.child(View().class("flex-1 min-w-0").child(crate::ui::heading(
				1,
				if practice {
					words.practice_scan_title()
				} else {
					words.scan_title()
				},
				Step::S5.size(),
				KEY,
			)))
			.child(figure(
				format!("{} / {}", trace.caught(), trace.sigil.lights.len()),
				Step::S3.size(),
				KEY,
			)),
	);
	column = column.child(
		body(guidance, Step::S3.size(), KEY)
			.test_id("hunt-scan-guidance")
			.aria_live(leptoskit::native::Live::Polite),
	);
	let floor = if let Some(cue) = &state.practice {
		cue.plan.is_surveyed().then(|| cue.plan.eye_height())
	} else {
		state
			.shared
			.survey
			.borrow()
			.as_ref()
			.and_then(|survey| survey.map().floor_depth())
	};
	if let Some(floor) = floor {
		column = column.child(figure(
			words.scan_floor_found(&format!("{floor:.1}")),
			Step::S2.size(),
			KEY,
		));
	}
	View().class("absolute inset-0").child(at_top(
		View().class("px-4 pt-3").child(
			paper_slip("hunt-scan")
				.class("flex-row items-center pl-1 pr-3 py-2 gap-2")
				.test_id("hunt-scan-panel")
				.child(leave_spacer())
				.child(column),
		),
	))
}

fn scan_line(words: &dyn Messages, state: &HuntState, trace: &SigilTrace) -> &'static str {
	let live = state.shared.live.borrow();
	let drag = live.tracking() == Tracking::Drag;
	let practice = state.brief.is_practice();

	if practice && drag && live.world_tracking().is_some() {
		return words.hunt_tracking_pause();
	}
	let lens = state.lens();
	if let Some(direction) = state.unseen_practice_place() {
		return practice_find_words(words, NextLight::of(&lens, &place_trace(direction)), drag);
	}
	next_light_words(words, NextLight::of(&lens, trace), drag, practice)
}

/// The action stays above the sigil's non-interactive drawing layer.
fn scan_skip(state: &HuntState) -> Option<Element> {
	let words = use_l10n();
	state.can_skip().then(|| {
		View()
			.class("absolute left-4 right-4 bottom-8 pb-safe items-center")
			.child(
				Slip::new(words.scan_skip())
					.test_id("hunt-skip")
					.on_press(|| with_hunt(HuntState::skip)),
			)
	})
}

/// What to do about the next light, in words that match the arrow and the
/// reticle. A drag says drag; a phone says turn.
fn next_light_words(
	words: &dyn Messages,
	next: NextLight,
	drag: bool,
	practice: bool,
) -> &'static str {
	match (next, drag) {
		(NextLight::Hold, _) if practice => words.practice_scan_hold(),
		(NextLight::Aim, _) if practice => words.practice_scan_aim(),
		(NextLight::Hold, _) => words.scan_hold(),
		(NextLight::Slow, _) => words.sigil_steady(),
		(NextLight::Aim, _) => words.scan_aim(),
		(NextLight::Left, false) => words.scan_turn_left(),
		(NextLight::Right, false) => words.scan_turn_right(),
		(NextLight::Up, false) => words.scan_look_up(),
		(NextLight::Down, false) => words.scan_look_down(),
		(NextLight::Left, true) => words.scan_drag_left(),
		(NextLight::Right, true) => words.scan_drag_right(),
		(NextLight::Up, true) => words.scan_drag_up(),
		(NextLight::Down, true) => words.scan_drag_down(),
	}
}

/// Where a practice's stray will come out, before its place is in view
/// enough to hang the light. The player is told which way to move rather
/// than left at a still 0 / 1.
fn practice_find_words(words: &dyn Messages, next: NextLight, drag: bool) -> &'static str {
	match (next, drag) {
		(NextLight::Left, false) => words.practice_find_left(),
		(NextLight::Right, false) => words.practice_find_right(),
		(NextLight::Up, false) => words.practice_find_up(),
		(NextLight::Down, false) => words.practice_find_down(),
		(NextLight::Left, true) => words.scan_drag_left(),
		(NextLight::Right, true) => words.scan_drag_right(),
		(NextLight::Up, true) => words.scan_drag_up(),
		(NextLight::Down, true) => words.scan_drag_down(),
		(NextLight::Aim | NextLight::Hold | NextLight::Slow, _) => words.practice_find_aim(),
	}
}

/// How much of the phone's view must lie in the room's level plane before
/// its heading is worth hanging a light on, as the cosine of the pitch: 0.26
/// is about 75 degrees. Pointed nearer straight up or down, the heading is
/// mostly hand tremor, and the place would be hung somewhere the player
/// cannot hold. The screen says to level the phone instead.
const PRACTICE_LEVEL_COS: f64 = 0.26;

fn practice_heading_usable(forward: Vec3) -> bool {
	forward.x.hypot(forward.z) >= PRACTICE_LEVEL_COS
}

/// The one line a practice says while the light is not yet hung: level the
/// phone, or which way the stray's place lies. A vertical phone is told to
/// level at once rather than to turn after a heading that is only tremor.
fn aligning_line(words: &dyn Messages, state: &HuntState) -> &'static str {
	let practice = state.brief.is_practice();
	let live = state.shared.live.borrow();
	let drag = live.tracking() == Tracking::Drag;
	let lens = state.lens();

	if practice && drag && live.world_tracking().is_some() {
		return words.hunt_tracking_pause();
	}
	// A camera practice's room is not read yet. Neither level nor a find
	// direction is true while the phone waits for its first picture: the
	// walker wants the floor and an edge in view, tilted down a little.
	if practice && state.waiting_for_camera_room() {
		return words.practice_scan_room();
	}
	if practice && !drag && !practice_heading_usable(lens.pose.forward) {
		return words.practice_find_level();
	}
	match &state.practice {
		Some(cue) => {
			practice_find_words(
				words,
				NextLight::of(&lens, &place_trace(state.practice_direction(cue))),
				drag,
			)
		}
		None if practice => words.practice_scan_starting(),
		None => words.scan_starting(),
	}
}

/// A trace whose only light is the place a practice's stray will come out,
/// used to guide the player back to the place when it is out of view.
fn place_trace(direction: Vec3) -> SigilTrace {
	SigilTrace::new(
		Sigil {
			lights: vec![SigilLight {
				yaw: 0.0,
				pitch: direction.pitch(),
			}],
			radius: 0.0,
			hold_seconds: 1.0,
			fray_seconds: None,
		},
		direction.yaw(),
	)
}

impl HuntState {
	/// What is drawn while the light is not yet hung: the ring that comes
	/// into register as the phone comes level, and, once it is, the way to
	/// where the light will hang. A camera practice waiting for its first
	/// picture draws neither: its cue is a transient guess, and the panel
	/// asks for the floor and an edge instead of a level hold.
	fn guide(&self, marks: &mut Sketch, lens: &Lens) {
		if self.waiting_for_camera_room() {
			return;
		}
		level_guide(marks, lens, self.arena.spot);
		if let Some(cue) = &self.practice
			&& practice_heading_usable(lens.pose.forward)
		{
			point_to(
				marks,
				lens,
				self.practice_direction(cue).normalized(),
				self.arena.spot,
			);
		}
	}
}

/// The moment between raising the blade and the sigil: the phone is finding
/// where it faces, and the player is told it is being waited on rather than
/// left at a still 0 / 3. A practice borrows the same moment to point out
/// where its stray will come out when the phone is not yet able to see it.
fn aligning(state: &HuntState) -> Element {
	let words = use_l10n();
	let practice = state.brief.is_practice();
	let line = aligning_line(&*words, state);

	let audio = state.audio;

	View().class("absolute inset-0").child(at_top(
		View().class("px-4 pt-3").child(
			paper_slip("hunt-scan")
				.class("flex-row items-center pl-1 pr-3 py-2 gap-2")
				.test_id("hunt-aligning")
				.child(leave_button(&*words, move || retreat(audio)))
				.child(leave_rule())
				.child(
					View()
						.class("flex-1 min-w-0 gap-1")
						.child(crate::ui::heading(
							1,
							if practice {
								words.practice_scan_title()
							} else {
								words.scan_title()
							},
							Step::S5.size(),
							KEY,
						))
						.child(
							body(line, Step::S3.size(), KEY)
								.aria_live(leptoskit::native::Live::Polite),
						),
				),
		),
	))
}

/// Whether the hunt briefing's step-by-step guide is expanded.
fn guide_open() -> RwSignal<bool> {
	thread_local! {
		static OPEN: RwSignal<bool> = crate::ui::lasting(|| RwSignal::new(false));
	}
	OPEN.with(|open| *open)
}

const fn rarity_pips(rarity: reapers_rules::Rarity) -> u8 {
	match rarity {
		reapers_rules::Rarity::Common => 1,
		reapers_rules::Rarity::Uncommon => 2,
		reapers_rules::Rarity::Rare => 3,
		reapers_rules::Rarity::Epic => 4,
	}
}

/// The compact opponent chooser inside a practice briefing: an ordinary
/// stray, or one of the off-market guest projects, each named for its own
/// chain and simulated creature. Choosing one starts a fresh practice
/// state; the blade still has to be raised before a camera is asked for.
fn practice_chooser(
	words: &dyn Messages,
	brief: HuntBrief,
	spot: crate::theme::Rgb,
	choose: &Arc<dyn Fn(Option<GuestProject>) + Send + Sync>,
) -> Element {
	let current = brief.guest;
	// On phones the stray takes the first row and the guests share the
	// second. At desktop width all three can sit at their natural widths.
	let stray = Chip::new(words.hunt_practice_choice_stray(), current.is_none(), spot)
		.test_id("hunt-practice-stray")
		.on_press({
			let choose = choose.clone();

			move || {
				if current.is_some() {
					choose(None);
				}
			}
		})
		.class("max-sm:w-full sm:grow");

	let mut choices = View().class("w-full flex-row flex-wrap gap-2").child(stray);
	for (project, id) in [
		(GuestProject::MekaVerse, "hunt-practice-mekaverse"),
		(GuestProject::Chikn, "hunt-practice-chikn"),
	] {
		let selected = current == Some(project);
		choices = choices.child(
			Chip::new(
				words.hunt_practice_guest_name(project.title(), project.chain()),
				selected,
				spot,
			)
			.accessibility_label(words.hunt_practice_guest_action(
				project.title(),
				project.chain(),
				HuntBrief::kind_of(words, project),
			))
			.test_id(id)
			.on_press({
				let choose = choose.clone();

				move || {
					if !selected {
						choose(Some(project));
					}
				}
			})
			.class("max-sm:flex-1 sm:grow text-center"),
		);
	}
	let note = match current {
		Some(project) => words.hunt_practice_guest_note(HuntBrief::kind_of(words, project)),
		None => words.hunt_practice_stray_note().to_owned(),
	};

	View()
		.class("w-full gap-2")
		.test_id("hunt-practice-chooser")
		.child(label(words.hunt_practice_choose(), Step::S2.size(), ASH))
		.child(choices)
		.child(
			crate::ui::aside(note)
				.class("max-w-[424px]")
				.test_id("hunt-practice-simulation"),
		)
}

/// What stands between the player and the hunt: opaque vigil page with the
/// husk's portrait and rarity pips, tactical summary rows, a collapsible
/// step-by-step guide so the primary button is never buried, and a pinned
/// "Raise the blade" primary CTA.
#[allow(
	clippy::too_many_lines,
	reason = "one briefing screen, read top to bottom"
)]
fn briefing(state: &HuntState, props: &HuntViewProps) -> Element {
	let words = use_l10n();
	let brief = state.brief;
	let audio = state.audio;
	let spot = crate::ui::light();
	let guide = guide_open();
	let expanded = guide.get();
	let seed = crate::theme::seed_for(&brief.nft.id());

	let first = if brief.is_practice() {
		words.hunt_practice_how()
	} else {
		words.hunt_how_sigil()
	};
	let title_room = (crate::ui::kit::measure() - 80.0).max(160.0);

	let mut names = View()
		.class("flex-1 min-w-0 gap-1")
		.child(label(
			if brief.is_guest() {
				words.hunt_practice_guest_label()
			} else if brief.is_practice() {
				words.hunt_practice_label()
			} else {
				words.hunt_sighted_label()
			},
			Step::S2.size(),
			ASH,
		))
		.child(
			crate::ui::fitted_title(
				brief.title(&*words),
				title_room,
				Step::S7,
				crate::theme::PAPER,
			)
			.test_id("hunt-briefing-title"),
		);
	let mut detail = View()
		.class("flex-row items-center gap-2")
		.child(crate::ui::kit::pips(rarity_pips(brief.nft.rarity()), seed))
		.child(label(
			crate::lookups::rarity_name(&*words, brief.nft.rarity()),
			Step::S1.size(),
			ASH,
		));
	if let Some(kind) = brief.kind(&*words) {
		detail = detail.child(label(kind, Step::S1.size(), ASH));
	}
	names = names.child(detail);

	let mut column = View()
		.class(format!(
			"w-full max-w-[{}px] self-center px-[{}px] pt-safe-offset-2 pb-6 gap-4",
			crate::theme::space::COLUMN_OUTER,
			crate::theme::space::MARGIN
		))
		.child(crate::ui::kit::BackButton::new().on_press(move || retreat(audio)))
		.child(
			View()
				.class("w-full flex-row items-center gap-4")
				.child(View().aria_hidden(true).child(crate::seams::husk_portrait(
					crate::seams::HuskPortraitProps {
						nft: brief.nft,
						size: 64,
						spent: false,
					},
				)))
				.child(names),
		);

	// A practice always opens on a random stray, so the chooser is an
	// optional turn rather than a step before the blade. A sighted hunt has
	// no such choice and never receives one.
	if brief.is_practice() {
		column = column.child(crate::ui::prose(words.hunt_safety()).class("max-w-[424px]"));
		if let Some(choose) = &props.on_practice {
			column = column.child(practice_chooser(&*words, brief, spot, choose));
		}
	} else {
		column = column.child(crate::ui::aside(words.hunt_safety()));
	}
	column = column.child(
		View()
			.class("w-full gap-1 pt-1")
			.child(
				crate::ui::kit::StatRow::new(
					words.vault_ward(),
					brief.nft.rarity().ward().to_string(),
				)
				.view(),
			)
			.child(
				crate::ui::kit::StatRow::new(
					words.oath_weapon(),
					crate::lookups::weapon_name(&*words, brief.loadout.weapon.kind),
				)
				.view(),
			),
	);

	let mut guide_section = View().class("w-full").child(
		crate::ui::kit::Row::new(words.hunt_how_title())
			.disclosure(expanded)
			.test_id("hunt-how-toggle")
			.on_press(move || guide.update(|open| *open = !*open)),
	);
	if expanded {
		let mut steps = View().class("w-full pt-2 gap-1");
		for (step, line) in [
			first,
			words.hunt_how_stalk(),
			words.hunt_how_fire(),
			words.hunt_how_weapons(),
			words.hunt_how_hold(),
			words.hunt_how_charge(),
			words.hunt_how_capture(),
		]
		.into_iter()
		.enumerate()
		{
			steps = steps
				.child(crate::ui::kit::StepRow::new(roman_numeral(step as i64 + 1), line).view());
		}
		guide_section = guide_section.child(steps);
	}
	column = column.child(guide_section);

	column = match props.on_difficulty.clone() {
		Some(cycle) => {
			let current = difficulty_name(&*words, state.difficulty);
			column.child(
				View()
					.class(
						"relative w-full min-h-[56px] flex-row items-center justify-between gap-3 py-2",
					)
					.child(body(
						words.hunt_difficulty(),
						Step::S4.size(),
						crate::theme::PAPER,
					))
					.child(
						crate::ui::kit::Chip::new(current, false, spot)
							.action()
							.accessibility_label(format!("{}: {current}", words.hunt_difficulty()))
							.test_id("hunt-difficulty")
							.on_press(move || cycle()),
					)
					.child(View().class("absolute left-0 right-0 bottom-[-2px]").child(
						crate::ui::kit::divider(crate::theme::seed_for(words.hunt_difficulty())),
					)),
			)
		}
		None => {
			column.child(
				crate::ui::kit::StatRow::new(
					words.hunt_difficulty(),
					difficulty_name(&*words, state.difficulty),
				)
				.view(),
			)
		}
	};

	View()
		.class(format!(
			"absolute inset-0 flex-1 {}",
			crate::theme::class::VIGIL_BG
		))
		.child(ScrollView().class("flex-1 w-full").child(column))
		.child(
			View()
				.class(format!(
					"w-full max-w-[{}px] self-center shrink-0 px-[{}px] pt-2 pb-safe-offset-4",
					crate::theme::space::COLUMN_OUTER,
					crate::theme::space::MARGIN
				))
				.child(
					crate::ui::kit::Primary::new(words.hunt_begin(), spot)
						.test_id("hunt-begin")
						.on_press(|| with_hunt_camera(HuntState::begin)),
				),
		)
}

#[cfg(test)]
mod tests {
	use leptoskit::reactive::owner::Owner;
	use leptoskit::scene3d::Backdrop;
	use leptoskit::scene3d::Op;
	use reapers_rules::Vec3;
	use reapers_world::ArPose;
	use reapers_world::to_platform;

	use crate::render::camera::look_at;
	#[test]
	fn pause_guidance_uses_the_localized_action_for_each_state() {
		use super::PauseStatus;
		use super::pause_words;
		use super::words;
		let words = words();
		assert_eq!(pause_words(words, PauseStatus::Playing), None);
		assert_eq!(
			pause_words(words, PauseStatus::Tracking),
			Some(words.hunt_tracking_pause())
		);
		assert_eq!(
			pause_words(words, PauseStatus::ReturnToStance),
			Some(words.hunt_stance_pause())
		);
		assert_eq!(
			pause_words(words, PauseStatus::ResumeHeldOrb),
			Some(words.hunt_orb_resume())
		);
	}
	use std::sync::Arc;

	use reapers_rules::HuntLoadout;
	use reapers_rules::market_listings;

	use super::*;
	use crate::seams::HuntBrief;

	fn hunt() -> HuntState {
		HuntState::new(&HuntViewProps {
			brief: HuntBrief {
				nft: market_listings()[0],
				seed: 7,
				loadout: HuntLoadout::BORROWED,
				sighting_id: Some(1),
				guest: None,
			},
			difficulty: Difficulty::default(),
			autoplay: false,
			on_finished: Arc::new(|_, _| {}),
			on_difficulty: None,
			on_practice: None,
		})
	}

	/// A practice hunt for `nft`, which owns nothing and settles nothing.
	fn practice_hunt(nft: reapers_rules::Nft, seed: i64) -> HuntState {
		HuntState::new(&HuntViewProps {
			brief: HuntBrief {
				nft,
				seed,
				loadout: HuntLoadout::BORROWED,
				sighting_id: None,
				guest: None,
			},
			difficulty: Difficulty::default(),
			autoplay: false,
			on_finished: Arc::new(|_, _| {}),
			on_difficulty: None,
			on_practice: None,
		})
	}

	/// A hunt whose host asks about the camera, as a phone does.
	fn gated() -> Rc<RefCell<HuntState>> {
		let hunt = Rc::new(RefCell::new(hunt()));
		{
			let mut state = hunt.borrow_mut();
			state.camera = Gate::new(true);
		}
		hunt
	}

	fn backdrops(hunt: &HuntState) -> Vec<Backdrop> {
		hunt.arena
			.scene
			.sent()
			.into_iter()
			.filter_map(|op| {
				match op {
					Op::SetBackdrop(backdrop) => Some(backdrop),
					_ => None,
				}
			})
			.collect()
	}

	#[test]
	fn an_inline_camera_grant_starts_a_hunt_once() {
		let hunt = gated();
		CURRENT.with_borrow_mut(|current| *current = Some(Rc::clone(&hunt)));
		camera::answer_next_inline(camera::Question::Check, Some(camera::Access::Granted));

		with_hunt_camera(HuntState::begin);

		assert_eq!(hunt.borrow().starts, 1);
	}

	#[test]
	fn a_hunt_entered_normally_shows_a_look_and_recovers_from_a_stalled_one() {
		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let hunt = gated();
		CURRENT.with_borrow_mut(|current| *current = Some(Rc::clone(&hunt)));
		let brief = hunt.borrow().brief;
		let owner = Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					hunt_view(&HuntViewProps {
						brief,
						difficulty: Difficulty::default(),
						autoplay: false,
						on_finished: Arc::new(|_, _| {}),
						on_difficulty: None,
						on_practice: None,
					})
				})
			},
			390.0,
			844.0,
		)
		.expect("the hunt mounts");

		// The threshold stands as it always has until the blade is pressed.
		assert!(tester.find(&Finder::test_id("hunt-begin")).is_ok());
		assert!(tester.find(&Finder::test_id("hunt-camera")).is_err());

		// The press looks at the OS first. Without an answer the screen says
		// it is checking, never that a prompt is up.
		tester
			.tap(&Finder::test_id("hunt-begin"))
			.expect("the blade presses");
		assert!(tester.find(&Finder::test_id("hunt-camera")).is_ok());
		assert!(
			tester.find(&Finder::text("Checking the camera")).is_ok(),
			"{}",
			tester.tree()
		);
		assert!(tester.find(&Finder::test_id("hunt-begin")).is_err());

		// A platform that never answers does not keep the panel in the look:
		// after its patience the ways on are offered instead.
		for _ in 0..190 {
			hunt.borrow_mut().tick(1.0 / 30.0);
		}
		tester.pump();
		assert!(
			tester
				.find(&Finder::text("Camera status unavailable"))
				.is_ok(),
			"{}",
			tester.tree()
		);
		assert!(tester.find(&Finder::text("The camera is off")).is_err());
		assert!(tester.find(&Finder::test_id("hunt-camera-allow")).is_err());
		assert!(tester.find(&Finder::test_id("hunt-camera-check")).is_ok());
		assert!(tester.find(&Finder::test_id("hunt-camera-without")).is_ok());

		camera::answer_next_inline(camera::Question::Status, None);
		tester
			.tap(&Finder::test_id("hunt-camera-check"))
			.expect("a failed retry still offers a status check");
		assert!(
			tester
				.find(&Finder::text("Camera status unavailable"))
				.is_ok()
		);
		assert!(!hunt.borrow().started);

		camera::answer_next_inline(camera::Question::Status, Some(camera::Access::Unknown));
		tester
			.tap(&Finder::test_id("hunt-camera-check"))
			.expect("an ambiguous status can be checked silently");
		assert_eq!(hunt.borrow().camera.stage(), camera::Stage::Denied);
		assert!(
			tester
				.find(&Finder::test_id("hunt-camera-settings"))
				.is_err()
		);
		assert!(!hunt.borrow().started);

		camera::answer_next_inline(camera::Question::Request, Some(camera::Access::CannotAsk));
		tester
			.tap(&Finder::test_id("hunt-camera-allow"))
			.expect("Allow is the explicit request");
		assert_eq!(hunt.borrow().camera.stage(), camera::Stage::Blocked);
		tester
			.tap(&Finder::test_id("hunt-camera-settings"))
			.expect("the blocked panel offers Settings");
		platform::run_until_stalled();
		tester.pump();
		assert!(
			tester.find(&Finder::text(
				"Reapers couldn't open Settings. Open your phone's Settings, allow Camera for Reapers, then return and check again."
			)).is_ok(),
			"{}",
			tester.tree()
		);
		assert_eq!(hunt.borrow().camera.stage(), camera::Stage::Blocked);

		camera::answer_next_inline(camera::Question::Status, Some(camera::Access::Granted));
		tester
			.tap(&Finder::test_id("hunt-camera-check"))
			.expect("a successful retry opens the hunt");
		assert!(tester.find(&Finder::test_id("hunt-camera")).is_err());
		assert_eq!(hunt.borrow().starts, 1);
	}

	#[test]
	fn a_blocked_camera_holds_the_hunt_at_the_threshold() {
		let hunt = gated();
		let mut state = hunt.borrow_mut();
		state.begin();

		assert_eq!(
			state.camera.stage(),
			camera::Stage::Checking,
			"the press looks at the OS before it asks it anything"
		);
		assert_eq!(state.stage, Stage::Briefing);
		assert!(!state.started);

		// The first look cannot tell a grant from a permission Android has
		// refused for good, so the OS is asked: a refusal it will not ask
		// again is what blocks the hunt.
		let checked = state.camera.asked();
		let request = state
			.camera_answered(checked, Some(camera::Access::Unknown))
			.expect("the OS's own question follows the ambiguous look");
		assert_eq!(
			state.camera.stage(),
			camera::Stage::Asking,
			"only the OS's own prompt is an asking panel"
		);
		assert!(request.generation > checked);
		assert_eq!(request.question, camera::Question::Request);
		state.camera_answered(request.generation, Some(camera::Access::CannotAsk));

		assert_eq!(state.camera.stage(), camera::Stage::Blocked);
		assert_eq!(state.stage, Stage::Briefing);
		assert!(!state.started, "no session starts behind the panel");
		assert!(!state.shared.camera_declined.get());
	}

	#[test]
	fn a_stalled_camera_look_offers_the_ways_on_instead_of_asking_for_ever() {
		// The reported second-hunt stall: the camera is granted, the phone's
		// status read never answers, and the screen used to sit in Asking
		// with a prompt that was not there. The look is given up on, the
		// panel offers the ways on, and the late answer starts nothing.
		let hunt = gated();
		let mut state = hunt.borrow_mut();
		state.begin();
		let checked = state.camera.asked();
		assert_eq!(state.camera.stage(), camera::Stage::Checking);

		for _ in 0..60 {
			state.tick(1.0 / 30.0);
		}
		assert_eq!(
			state.camera.stage(),
			camera::Stage::Checking,
			"the look is still within its patience"
		);
		for _ in 0..130 {
			state.tick(1.0 / 30.0);
		}
		assert_eq!(state.camera.stage(), camera::Stage::Unavailable);
		assert!(!state.started);

		// A grant that arrives for the abandoned look is stale.
		state.camera_answered(checked, Some(camera::Access::Granted));
		assert!(!state.started);
		assert_eq!(state.camera.stage(), camera::Stage::Unavailable);

		// The player's own press checks again, and the grant starts the hunt.
		let asked = {
			let before = state.camera.asked();
			state.ask_camera(camera::Question::Status);
			assert!(state.camera.asked() > before);
			state.camera.asked()
		};
		state.camera_answered(asked, Some(camera::Access::Granted));
		assert!(state.started);
		assert_eq!(state.stage, Stage::Aligning);
	}

	#[test]
	fn a_press_during_a_look_replaces_it_and_the_older_answer_starts_nothing() {
		let hunt = gated();
		let mut state = hunt.borrow_mut();
		state.begin();
		let first = state.camera.asked();
		state.begin();
		let second = state.camera.asked();
		assert!(second > first, "the second press asks again");

		state.camera_answered(first, Some(camera::Access::Granted));
		assert!(!state.started, "the replaced look's answer is stale");
		state.camera_answered(second, Some(camera::Access::Granted));
		assert!(
			state.started,
			"the stale answer cannot clear the newer look"
		);
	}

	#[test]
	fn a_checked_grant_starts_the_hunt_without_asking_again() {
		let hunt = gated();
		let mut state = hunt.borrow_mut();
		state.begin();
		let checked = state.camera.asked();
		state.camera_answered(checked, Some(camera::Access::Granted));

		assert!(state.started);
		assert_eq!(state.stage, Stage::Aligning);
		assert_eq!(state.camera.stage(), camera::Stage::Open);
		assert_eq!(
			state.camera.asked(),
			checked,
			"a granted camera is not asked for again"
		);
	}

	#[test]
	fn a_granted_camera_starts_the_hunt_once_and_a_refusal_can_still_hunt_without_it() {
		let hunt = gated();
		{
			let mut state = hunt.borrow_mut();
			state.begin();
			let asked = state.camera.asked();
			state.camera_answered(asked, Some(camera::Access::Granted));

			assert!(state.started);
			assert_eq!(state.stage, Stage::Aligning);
			assert_eq!(state.starts, 1);
			assert!(!state.shared.camera_declined.get());

			state.begin();
			assert_eq!(state.starts, 1, "a second press follows the platform once");
		}

		let hunt = gated();
		let mut state = hunt.borrow_mut();
		state.begin();
		let asked = state.camera.asked();
		state.camera_answered(asked, Some(camera::Access::CannotAsk));
		state.without_camera();

		assert!(state.started);
		assert_eq!(state.stage, Stage::Aligning);
		assert!(state.shared.camera_declined.get());
	}

	#[test]
	fn a_grant_made_in_the_settings_starts_the_hunt_only_once_the_game_is_back() {
		let hunt = gated();
		let mut state = hunt.borrow_mut();
		state.begin();
		let asked = state.camera.asked();
		state.camera_answered(asked, Some(camera::Access::CannotAsk));
		let now = camera::clock(state.seconds);
		state.camera.settings_result(true, now);
		assert_eq!(state.camera.stage(), camera::Stage::Waiting);

		// A look sent just before the settings came to the front is answered
		// with the grant made there.
		state.seconds += 1.0;
		let poll = state.poll_camera().expect("the settings are watched");
		crate::platform::set_visible(false);
		state.camera_answered(poll.generation, Some(camera::Access::Granted));
		assert!(!state.started, "no session is started out of sight");
		state.seconds += 5.0;
		assert!(
			state.poll_camera().is_none(),
			"nothing is asked out of sight"
		);

		crate::platform::set_visible(true);
		let poll = state.poll_camera().expect("a look on return");
		state.camera_answered(poll.generation, Some(camera::Access::Granted));
		assert!(state.started);
		assert_eq!(state.starts, 1);
	}

	#[test]
	fn a_running_session_is_not_handed_the_camera_out_of_sight() {
		let hunt = gated();
		let mut state = hunt.borrow_mut();
		state.begin();
		let asked = state.camera.asked();
		state.camera_answered(asked, Some(camera::Access::Granted));
		// The session opened without the picture.
		state.shared.active.set(true);
		state.shared.live.borrow_mut().camera = false;

		state.seconds += 4.0;
		let poll = state
			.poll_camera()
			.expect("a pictureless session is watched");
		crate::platform::set_visible(false);
		state.camera_answered(poll.generation, Some(camera::Access::Granted));
		assert!(!state.shared.reopen_camera.get());

		crate::platform::set_visible(true);
		let poll = state.poll_camera().expect("a look on return");
		state.camera_answered(poll.generation, Some(camera::Access::Granted));
		assert!(state.shared.reopen_camera.get());
	}

	#[test]
	fn a_hunt_that_was_retired_is_not_picked_up_again() {
		let first = gated();
		CURRENT.with_borrow_mut(|current| *current = Some(Rc::clone(&first)));
		first.borrow_mut().retire();
		let props = HuntViewProps {
			brief: first.borrow().brief,
			difficulty: Difficulty::default(),
			autoplay: false,
			on_finished: Arc::new(|_, _| {}),
			on_difficulty: None,
			on_practice: None,
		};

		let second = hunt_for(&props);
		assert!(
			!Rc::ptr_eq(&first, &second),
			"a hunt whose ticker stopped and whose platform was let go is not reused"
		);
		assert!(!second.borrow().shared.done.get());
		assert!(
			current().is_some_and(|current| Rc::ptr_eq(&current, &second)),
			"the fresh hunt is the one on screen"
		);
	}

	#[test]
	fn an_answer_that_arrives_after_the_hunt_has_gone_starts_nothing() {
		let hunt = gated();
		let mut state = hunt.borrow_mut();
		state.begin();
		let asked = state.camera.asked();

		state.retire();
		state.camera_answered(asked, Some(camera::Access::Granted));

		assert!(!state.started);
		assert!(!state.camera.is_open());
	}

	#[test]
	fn a_practice_briefing_offers_both_guests_the_stray_and_a_way_to_choose() {
		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let project = GuestProject::Chikn;
		let brief = HuntBrief {
			nft: project.skin(7),
			seed: 7,
			loadout: HuntLoadout::BORROWED,
			sighting_id: None,
			guest: Some(project),
		};
		let picks = Arc::new(std::sync::Mutex::new(Vec::new()));
		let recorded = picks.clone();
		let on_practice: Arc<dyn Fn(Option<GuestProject>) + Send + Sync> =
			Arc::new(move |project| {
				recorded.lock().expect("the picks").push(project);
			});
		let offered = on_practice.clone();
		let owner = Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					hunt_view(&HuntViewProps {
						brief,
						difficulty: Difficulty::default(),
						autoplay: false,
						on_finished: Arc::new(|_, _| {}),
						on_difficulty: None,
						on_practice: Some(offered.clone()),
					})
				})
			},
			390.0,
			844.0,
		)
		.expect("the practice mounts");

		assert!(
			tester
				.find(&Finder::test_id("hunt-practice-chooser"))
				.is_ok()
		);
		assert!(tester.find(&Finder::test_id("hunt-practice-stray")).is_ok());
		assert!(
			tester
				.find(&Finder::test_id("hunt-practice-mekaverse"))
				.is_ok()
		);
		assert!(tester.find(&Finder::test_id("hunt-practice-chikn")).is_ok());
		assert!(
			tester
				.find(&Finder::test_id("hunt-practice-simulation"))
				.is_ok(),
			"the chooser says the guests are simulated stand-ins"
		);
		assert!(
			tester
				.find(&Finder::text(
					"A simulated aerial bird. No wallet, no rewards.",
				))
				.is_ok(),
			"the selected guest's note says what it is and that nothing is owed"
		);
		assert!(
			tester.find(&Finder::text("Chikn · Avalanche")).is_ok(),
			"the selected guest keeps its project and chain in the briefing"
		);
		assert!(
			tester.find(&Finder::text(brief.nft.title())).is_err(),
			"the borrowed Solana skin is never printed to the player\n{}",
			tester.tree()
		);

		// The selected guest is already the practice; choosing it changes
		// nothing. The other choices are one press away.
		tester
			.tap(&Finder::test_id("hunt-practice-chikn"))
			.expect("the selected guest is pressable");
		tester.pump();
		assert!(picks.lock().expect("the picks").is_empty());
		tester
			.tap(&Finder::test_id("hunt-practice-stray"))
			.expect("the stray is offered");
		tester
			.tap(&Finder::test_id("hunt-practice-mekaverse"))
			.expect("MekaVerse is offered");
		tester.pump();
		assert_eq!(
			*picks.lock().expect("the picks"),
			[None, Some(GuestProject::MekaVerse)]
		);
	}

	#[test]
	fn a_stray_practice_briefing_names_both_guest_gaits_before_any_is_chosen() {
		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let brief = HuntBrief {
			nft: market_listings()[0],
			seed: 7,
			loadout: HuntLoadout::BORROWED,
			sighting_id: None,
			guest: None,
		};
		let on_practice: Arc<dyn Fn(Option<GuestProject>) + Send + Sync> = Arc::new(|_| {});
		let owner = Owner::new();
		let tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					hunt_view(&HuntViewProps {
						brief,
						difficulty: Difficulty::default(),
						autoplay: false,
						on_finished: Arc::new(|_, _| {}),
						on_difficulty: None,
						on_practice: Some(on_practice.clone()),
					})
				})
			},
			390.0,
			844.0,
		)
		.expect("the stray practice mounts");

		assert!(tester.find(&Finder::text("MEKAVERSE · ETHEREUM")).is_ok());
		assert!(tester.find(&Finder::text("CHIKN · AVALANCHE")).is_ok());
		assert!(
			tester
				.find(&Finder::text(
					"MekaVerse is the ground robot; Chikn is the aerial bird. Both are simulated, with no wallet and no rewards.",
				))
				.is_ok(),
			"the chooser names each guest's gait and that nothing is at stake"
		);
	}

	#[test]
	fn choosing_a_guest_starts_the_practice_afresh_at_the_briefing_without_asking_the_camera() {
		let first = Rc::new(RefCell::new({
			let mut hunt = practice_hunt(GuestProject::MekaVerse.skin(7), 7);
			hunt.brief.guest = Some(GuestProject::MekaVerse);
			hunt
		}));
		CURRENT.with_borrow_mut(|current| *current = Some(Rc::clone(&first)));

		let project = GuestProject::Chikn;
		let props = HuntViewProps {
			brief: HuntBrief {
				nft: project.skin(9),
				seed: 9,
				loadout: HuntLoadout::BORROWED,
				sighting_id: None,
				guest: Some(project),
			},
			difficulty: Difficulty::default(),
			autoplay: false,
			on_finished: Arc::new(|_, _| {}),
			on_difficulty: None,
			on_practice: Some(Arc::new(|_| {})),
		};

		let second = hunt_for(&props);
		assert!(
			!Rc::ptr_eq(&first, &second),
			"a changed guest is not the hunt that was on screen"
		);
		assert!(
			first.borrow().shared.done.get(),
			"the old practice is retired"
		);
		let state = second.borrow();
		assert_eq!(state.stage, Stage::Briefing);
		assert_eq!(state.brief.guest, Some(project));
		assert_eq!(state.brief.nft, project.skin(9));
		assert!(!state.started);
		assert_eq!(
			state.camera.asked(),
			0,
			"changing the practice asks nothing of the camera"
		);
	}

	#[test]
	fn a_sighted_hunt_never_offers_a_guest_project() {
		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let brief = HuntBrief {
			nft: market_listings()[0],
			seed: 7,
			loadout: HuntLoadout::BORROWED,
			sighting_id: Some(1),
			guest: None,
		};
		let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
		let called = calls.clone();
		let on_practice: Arc<dyn Fn(Option<GuestProject>) + Send + Sync> = Arc::new(move |_| {
			called.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
		});
		let owner = Owner::new();
		let tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					hunt_view(&HuntViewProps {
						brief,
						difficulty: Difficulty::default(),
						autoplay: false,
						on_finished: Arc::new(|_, _| {}),
						on_difficulty: None,
						on_practice: Some(on_practice.clone()),
					})
				})
			},
			390.0,
			844.0,
		)
		.expect("the sighted hunt mounts");

		assert!(
			tester
				.find(&Finder::test_id("hunt-practice-chooser"))
				.is_err()
		);
		assert_eq!(
			calls.load(std::sync::atomic::Ordering::Relaxed),
			0,
			"a sighted hunt is never switched to a guest"
		);
	}

	#[test]
	fn the_camera_and_its_question_change_what_the_hunt_draws_at_rest() {
		let mut hunt = hunt();
		let before = hunt.fingerprint();
		hunt.shared.live.borrow_mut().camera = true;
		let picture = hunt.fingerprint();
		assert_ne!(
			before, picture,
			"the camera's picture replaces the drawn room"
		);

		hunt.camera = Gate::new(true);
		hunt.begin();
		let asking = hunt.fingerprint();
		assert_ne!(picture, asking, "the question is a panel of its own");
	}

	/// The drawings the hunt has asked for, without subscribing a render.
	fn drawings(hunt: &HuntState) -> u64 {
		use leptoskit::reactive::traits::GetUntracked;

		hunt.drawn.get_untracked()
	}

	#[test]
	fn a_changing_hunt_draws_each_display_frame_up_to_a_hundred_and_twenty() {
		let owner = Owner::new();
		owner.with(|| {
			// 144 Hz is here to hold the cap: no phone draws the overlay more
			// than a hundred and twenty times in a second, however fast its
			// frames come.
			for rate in [60_u32, 90, 120, 144] {
				let mut hunt = hunt();
				let interval = 1.0 / f64::from(rate);
				let mut seconds = 0.0;
				let mut frames = 0_u64;
				// One second of a display's frames, each a little early or
				// late. The phone is turning the whole time, so every frame
				// has something new to draw.
				for frame in 0..rate {
					let delta = interval * if frame % 2 == 0 { 0.9 } else { 1.1 };
					seconds += delta;
					frames += 1;
					turn(
						&hunt,
						tilted(-0.2 - 0.01 * f64::from(frame + 1), 0.0, 0.0),
						seconds,
					);
					hunt.tick(delta);
				}
				let expected = u64::from(rate.min(120));
				let drawn = drawings(&hunt);
				assert!(
					drawn + 1 >= expected,
					"{rate} Hz drew {drawn} of {frames} frames in a second"
				);
				assert!(
					drawn <= expected,
					"{rate} Hz drew {drawn} times in one second of frames"
				);
			}
		});
	}

	#[test]
	fn a_still_phone_does_not_draw_the_overlay_again() {
		let owner = Owner::new();
		owner.with(|| {
			let mut hunt = hunt();
			let pose = tilted(0.4, -0.05, 0.0);
			hold(&hunt, pose, 0.0);
			hunt.tick(1.0 / 60.0);
			let drawn = drawings(&hunt);
			let fingerprint = hunt.fingerprint();
			assert!(drawn > 0, "the first frame is drawn");

			let mut at = 1.0 / 60.0;
			for _ in 0..120 {
				at += 1.0 / 120.0;
				hold(&hunt, pose, at);
				hunt.tick(1.0 / 120.0);
			}
			assert_eq!(
				hunt.fingerprint(),
				fingerprint,
				"a still phone has nothing new to draw"
			);
			assert_eq!(drawings(&hunt), drawn, "a still phone is not drawn again");
		});
	}

	/// The listings a practice draws from: the common and uncommon strays,
	/// one that walks and one that flies among them.
	fn strays() -> Vec<reapers_rules::Nft> {
		use reapers_rules::Rarity;

		market_listings()
			.into_iter()
			.filter(|nft| nft.rarity() <= Rarity::Uncommon)
			.collect()
	}

	#[test]
	fn a_hunt_prints_in_its_reapers_spot() {
		use reapers_rules::ReaperClass;

		for class in [ReaperClass::Ferryman, ReaperClass::Mourner] {
			let hunt = HuntState::new(&HuntViewProps {
				brief: HuntBrief {
					nft: market_listings()[0],
					seed: 7,
					loadout: HuntLoadout {
						reaper_class: class,
						..HuntLoadout::BORROWED
					},
					sighting_id: None,
					guest: None,
				},
				difficulty: Difficulty::default(),
				autoplay: false,
				on_finished: Arc::new(|_, _| {}),
				on_difficulty: None,
				on_practice: None,
			});
			assert_eq!(hunt.arena.spot, crate::ink::light(class), "{class:?}");
		}
	}

	/// A turn of `angle` about the platform's vertical, as a quaternion.
	fn turned(angle: f64) -> [f64; 4] {
		[0.0, (angle / 2.0).sin(), 0.0, (angle / 2.0).cos()]
	}

	#[test]
	fn the_sigil_waits_for_the_source_in_use_and_hangs_its_first_light_ahead() {
		let mut hunt = hunt();
		hunt.begin();

		assert!(
			matches!(hunt.stage, Stage::Aligning),
			"no trace is hung before a source has answered"
		);

		// A platform has been asked and has not answered yet; the sigil
		// waits rather than hanging from the drag's arbitrary origin.
		hunt.shared.live.borrow_mut().expect_platform();
		assert!(hunt.shared.live.borrow().ready_pose().is_none());
		hunt.tick(HuntController::TICK_SECONDS);
		assert!(matches!(hunt.stage, Stage::Aligning));

		// Its first frame faces far from the drag's origin. The sigil is
		// hung on that frame, so its first light is where the phone now
		// points, not at the drag's old origin.
		hunt.shared
			.live
			.borrow_mut()
			.track(turned(-2.4), 0.0, Tracking::Turning);
		hunt.tick(HuntController::TICK_SECONDS);

		let view = hunt.shared.live.borrow().pose().forward;
		let Stage::Tracing(trace) = &hunt.stage else {
			panic!(
				"the sigil hangs once the platform answers\n{:?}",
				hunt.stage
			);
		};
		let first = trace.direction_of(0);
		assert!(
			wrap_angle(first.yaw() - view.yaw()).abs() < 1e-9,
			"the first light is where the player faces, not behind them"
		);
	}

	#[test]
	fn with_no_platform_the_drag_is_the_source_and_the_sigil_hangs_at_once() {
		let mut hunt = hunt();
		hunt.begin();
		assert_eq!(hunt.shared.live.borrow().sensor(), Sensor::Missing);

		hunt.tick(HuntController::TICK_SECONDS);

		assert!(
			matches!(hunt.stage, Stage::Tracing(_)),
			"a browser or simulator traces at once"
		);
		assert_eq!(hunt.shared.live.borrow().tracking(), Tracking::Drag);
	}

	#[test]
	fn a_platform_that_stays_silent_is_let_go_after_the_wait_is_told() {
		let mut hunt = hunt();
		hunt.begin();
		hunt.shared.live.borrow_mut().expect_platform();

		hunt.tick(SIGIL_WAIT_SECONDS + HuntController::TICK_SECONDS);

		assert!(
			matches!(hunt.stage, Stage::Tracing(_)),
			"the drag takes over rather than waiting for ever"
		);
		assert_eq!(hunt.shared.live.borrow().sensor(), Sensor::Missing);
		assert_eq!(hunt.shared.live.borrow().tracking(), Tracking::Drag);
	}

	#[test]
	fn a_platform_that_answers_after_the_drag_hangs_the_first_light_again() {
		let mut hunt = hunt();
		hunt.begin();
		hunt.shared.live.borrow_mut().expect_platform();
		hunt.tick(SIGIL_WAIT_SECONDS + HuntController::TICK_SECONDS);
		assert!(hunt.sigil_on_drag, "the drag stood in for the platform");

		hunt.shared
			.live
			.borrow_mut()
			.track(turned(-2.0), 0.0, Tracking::Turning);
		hunt.tick(HuntController::TICK_SECONDS);

		let view = hunt.shared.live.borrow().pose().forward;
		let Stage::Tracing(trace) = &hunt.stage else {
			panic!("the sigil is still traced");
		};
		assert!(
			wrap_angle(trace.direction_of(0).yaw() - view.yaw()).abs() < 1e-9,
			"nothing had caught, so the first light moves to where the platform now points"
		);
		assert!(!hunt.sigil_on_drag);
	}

	#[test]
	fn a_fixed_sigil_is_not_re_anchored_when_tracking_pauses_and_returns() {
		let mut hunt = hunt();
		hunt.begin();
		hunt.shared.live.borrow_mut().expect_platform();
		hunt.shared
			.live
			.borrow_mut()
			.track(turned(1.0), 0.0, Tracking::Turning);
		hunt.tick(HuntController::TICK_SECONDS);

		let Stage::Tracing(trace) = &hunt.stage else {
			panic!("the sigil hangs");
		};
		let before: Vec<_> = (0..trace.sigil.lights.len())
			.map(|light| trace.direction_of(light))
			.collect();

		hunt.shared.live.borrow_mut().advance(2.0);
		hunt.tick(HuntController::TICK_SECONDS);
		hunt.shared
			.live
			.borrow_mut()
			.track(turned(4.2), 3.0, Tracking::Turning);
		hunt.tick(HuntController::TICK_SECONDS);

		let Stage::Tracing(trace) = &hunt.stage else {
			panic!("the sigil is still traced");
		};
		for (light, expected) in before.iter().enumerate() {
			assert_eq!(trace.direction_of(light), *expected);
		}
	}

	/// Feeds a real phone pose through `LivePose`, with the phone rolled a
	/// quarter turn. This exercises the same coordinates as Android's XR
	/// frames, instead of the autoplay controller or the skip button.
	fn point(hunt: &HuntState, target: Vec3, time: f64) {
		let pose = ArPose::looking(target, 0.0);
		let rotation = look_at(
			[0.0; 3],
			to_platform(target).map(|x| x as f32),
			to_platform(pose.right * -1.0).map(|x| x as f32),
		)
		.rotation
		.map(f64::from);
		hunt.shared
			.live
			.borrow_mut()
			.world_frame(rotation, [0.0; 3], time, true);
	}

	/// Feeds a level phone pose through `LivePose`: the same coordinates as a
	/// phone held upright, with its own up where the platform's is.
	fn level(hunt: &HuntState, target: Vec3, time: f64) {
		hold(hunt, tilted(target.yaw(), target.pitch(), 0.0), time);
	}

	/// The landscape screen measured on the Saga, in the app's layout
	/// units: the camera picture is wider than it is tall, which is what
	/// changes the lens and the margin a held stray must be inside.
	const LANDSCAPE: (f64, f64) = (2280.0, 1080.0);

	/// A phone pointed at `yaw` and `pitch`, rolled `roll` about its own
	/// forward: a hand holding it in landscape, tilted either way.
	fn tilted(yaw: f64, pitch: f64, roll: f64) -> ArPose {
		let level = ArPose::from_angles(yaw, pitch, 0.0);

		if roll == 0.0 {
			return level;
		}

		let (sine, cosine) = roll.sin_cos();

		ArPose {
			forward: level.forward,
			up: level.up * cosine + level.right * sine,
			right: level.right * cosine - level.up * sine,
			turn_speed: 0.0,
		}
	}

	/// The platform's rotation for a held [`ArPose`]: the same axes the
	/// camera's own view is built from, in the platform's space.
	fn rotation_of(pose: ArPose) -> [f64; 4] {
		look_at(
			[0.0; 3],
			to_platform(pose.forward).map(|value| value as f32),
			to_platform(pose.up).map(|value| value as f32),
		)
		.rotation
		.map(f64::from)
	}

	/// Feeds `pose` as `ARCore` or `ARKit` would, with a valid position.
	fn hold(hunt: &HuntState, pose: ArPose, time: f64) {
		hold_at(hunt, pose, [0.0; 3], time);
	}

	fn hold_at(hunt: &HuntState, pose: ArPose, position: [f64; 3], time: f64) {
		hunt.shared
			.live
			.borrow_mut()
			.world_frame(rotation_of(pose), position, time, true);
	}

	/// Feeds `pose` as the rotation sensor would, with no position.
	fn turn(hunt: &HuntState, pose: ArPose, time: f64) {
		hunt.shared
			.live
			.borrow_mut()
			.track(rotation_of(pose), time, Tracking::Turning);
	}

	/// Takes a pair of pictures of `room` into the hunt's survey and walking
	/// grid, as the camera's task does when depth arrives, and fixes the
	/// room's frame from the first one that teaches anything.
	fn read_room(hunt: &HuntState, room: &reapers_world::DrawnRoom) -> bool {
		let mut learnt = false;
		for (yaw, pitch) in [(0.0, -35.0), (25.0, -30.0)] {
			let picture = room.picture(yaw, pitch);
			let mut survey = hunt.shared.survey.borrow_mut();
			let survey = survey.as_mut().expect("a practice reads a room");
			let mut grid = hunt.shared.grid.borrow_mut();
			learnt |= survey.add_with_grid(&picture, grid.as_mut());
		}
		if learnt && hunt.shared.room_frame.get().is_none() {
			hunt.shared.room_frame.set(Some([0.0; 3]));
		}
		learnt
	}

	#[test]
	fn a_camera_practice_waits_for_the_first_picture_before_admitting_its_stray() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			hunt.size_override = Some(LANDSCAPE);
			let aim = tilted(0.0, -0.02, 0.0);
			hold(&hunt, aim, 0.0);
			// The camera's session is open, but depth is a frame behind it:
			// the flag the platform reports is still false when the first
			// orientation arrives.
			hunt.shared.active.set(true);
			{
				let mut live = hunt.shared.live.borrow_mut();
				live.camera = true;
				live.can_read_depth = true;
			}
			assert!(!hunt.shared.live.borrow().depth);
			hunt.begin();

			for _ in 0..5 {
				hunt.tick(0.1);
			}
			assert_eq!(
				hunt.stage,
				Stage::Aligning,
				"the cue waits for the room the camera is reading"
			);
			assert!(
				hunt.practice
					.as_ref()
					.is_some_and(|cue| !cue.plan.is_surveyed()),
				"the waiting cue has no room yet"
			);

			let mut room = crate::dev::drawn_room::kitchen();
			room.eye_height = 1.45;
			assert!(read_room(&hunt, &room), "the first picture is read");
			hunt.tick(0.1);

			let mut at = 0.5;
			let mut tries = 0;
			while hunt.stage == Stage::Aligning {
				let place = hunt
					.practice
					.as_ref()
					.expect("the cue knows its place")
					.direction;
				at += 0.1;
				hold(&hunt, tilted(place.yaw(), place.pitch(), 0.0), at);
				hunt.tick(0.1);
				tries += 1;
				assert!(tries < 5, "the surveyed place never came into view");
			}
			let Stage::Tracing(trace) = &hunt.stage else {
				panic!("the surveyed cue is admitted: {:?}", hunt.stage);
			};
			let cue = hunt.practice.as_ref().expect("an admitted cue");
			assert!(
				cue.plan.is_surveyed(),
				"the stray stands in the room the picture read"
			);
			assert!(
				cue.plan.knows_room(),
				"the walker walks the grid the same picture built"
			);
			let admitted = cue.plan.clone();
			let direction = cue.direction;
			let lights = trace.sigil.lights.clone();

			// A later picture cannot move a cue that was already admitted.
			assert!(read_room(&hunt, &reapers_world::DrawnRoom::walled(7.0)));
			hunt.tick(0.1);
			assert_eq!(
				hunt.practice.as_ref().expect("the admitted cue").plan,
				admitted,
				"the cue's plan stays where it was admitted"
			);
			let Stage::Tracing(trace) = &hunt.stage else {
				panic!("the cue keeps tracing: {:?}", hunt.stage);
			};
			assert_eq!(trace.sigil.lights, lights);

			let mut frames = 0;
			while hunt.stage != Stage::Fighting {
				at += 0.1;
				hold(&hunt, tilted(direction.yaw(), direction.pitch(), 0.0), at);
				hunt.tick(0.1);
				frames += 1;
				assert!(frames < 40, "the stray never came out: {:?}", hunt.stage);
			}
			let controller = hunt.arena.controller.as_ref().expect("the fight");
			assert_eq!(
				controller.sim().plan(),
				&admitted,
				"the fight is the room the cue admitted"
			);
			assert!(controller.sim().plan().knows_room());
		});
	}

	#[test]
	fn a_camera_practice_starts_in_the_open_room_when_depth_never_arrives() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			hunt.size_override = Some(LANDSCAPE);
			let aim = tilted(0.0, -0.02, 0.0);
			hold(&hunt, aim, 0.0);
			hunt.shared.active.set(true);
			{
				let mut live = hunt.shared.live.borrow_mut();
				live.camera = true;
				live.can_read_depth = true;
			}
			assert!(!hunt.shared.live.borrow().depth);
			hunt.begin();

			// Hold the pose the whole wait, as a phone held still sends it,
			// in steps small against the constant rather than a guessed
			// count that outgrows it.
			let step = PRACTICE_GRID_WAIT_SECONDS / 70.0;
			let mut at = 0.0;
			for _ in 1..70 {
				at += step;
				hold(&hunt, aim, at);
				hunt.tick(step);
			}
			assert_eq!(
				hunt.stage,
				Stage::Aligning,
				"the wait is still running before its bound"
			);
			assert!(
				!hunt.practice_grid_wait_over(),
				"the wait has not yet run out"
			);
			// A frame's share of a second is not exact: the bound, not a
			// frame count, ends the wait.
			for _ in 0..3 {
				at += step;
				hold(&hunt, aim, at);
				hunt.tick(step);
			}
			assert!(
				hunt.practice_grid_wait_over(),
				"the acquisition window is bounded"
			);
			let place = hunt
				.practice
				.as_ref()
				.expect("the cue knows its place")
				.direction;
			let mut tries = 0;
			while hunt.stage == Stage::Aligning {
				at += 0.1;
				hold(&hunt, tilted(place.yaw(), place.pitch(), 0.0), at);
				hunt.tick(0.1);
				tries += 1;
				assert!(
					tries < 5,
					"a picture that never arrives does not hold the hunt: {:?}",
					hunt.stage
				);
			}
			assert!(
				matches!(hunt.stage, Stage::Tracing(_)),
				"a picture that never arrives does not hold the hunt: {:?}",
				hunt.stage
			);
			let cue = hunt.practice.as_ref().expect("the cue is admitted");
			assert!(
				!cue.plan.is_surveyed(),
				"an empty room is what the practice has to stand on"
			);
			let direction = cue.direction;

			let mut frames = 0;
			while hunt.stage != Stage::Fighting {
				at += 0.1;
				hold(&hunt, tilted(direction.yaw(), direction.pitch(), 0.0), at);
				hunt.tick(0.1);
				frames += 1;
				assert!(frames < 40, "the stray never came out: {:?}", hunt.stage);
			}
			let controller = hunt.arena.controller.as_ref().expect("the fight");
			assert!(!controller.sim().plan().is_surveyed());
			assert!(!controller.sim().plan().knows_room());
		});
	}

	#[test]
	#[allow(
		clippy::too_many_lines,
		reason = "one journey: the wait's skip, then a room that ends it"
	)]
	fn a_camera_practice_offers_its_skip_at_once_and_ends_its_wait_when_a_room_arrives() {
		use leptoskit::reactive::traits::GetUntracked;

		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let aim = tilted(0.0, -0.02, 0.0);

			// The wait is a camera's, so the way out is offered at once and
			// the panel asks for a floor and an edge, not for level or a
			// stray that is only a guess until the room is charted.
			let mut hunt = practice_hunt(nft, 7);
			hunt.size_override = Some(LANDSCAPE);
			hold(&hunt, aim, 0.0);
			hunt.shared.active.set(true);
			{
				let mut live = hunt.shared.live.borrow_mut();
				live.camera = true;
				live.can_read_depth = true;
			}
			hunt.begin();
			assert!(hunt.waiting_for_camera_room());
			assert!(
				hunt.can_skip(),
				"the existing skip is offered from the first frame of the wait"
			);
			assert_eq!(
				aligning_line(words(), &hunt),
				words().practice_scan_room(),
				"the wait asks for a floor and an edge, not a level hold"
			);
			let mut marks = crate::hunt::overlay::Sketch::default();
			hunt.guide(&mut marks, &hunt.lens());
			assert!(
				marks.is_empty(),
				"the wait points at no cue the first picture will move"
			);
			let drawn = hunt.drawn.get_untracked();
			hunt.tick(0.1);
			assert!(
				hunt.drawn.get_untracked() > drawn,
				"the skip is drawn on the wait's first frame"
			);
			hunt.skip();
			assert_eq!(
				hunt.stage,
				Stage::Fighting,
				"skipping leaves the wait at once"
			);

			// A room charted at about five seconds ends the wait before its
			// seven, and the cue it admits stands in that room.
			let mut hunt = practice_hunt(nft, 7);
			hunt.size_override = Some(LANDSCAPE);
			hold(&hunt, aim, 0.0);
			hunt.shared.active.set(true);
			{
				let mut live = hunt.shared.live.borrow_mut();
				live.camera = true;
				live.can_read_depth = true;
			}
			hunt.begin();
			let step = 0.1;
			let mut at = 0.0;
			for _ in 0..49 {
				at += step;
				hold(&hunt, aim, at);
				hunt.tick(step);
			}
			assert!(
				hunt.waiting_for_camera_room(),
				"the wait is still running at five seconds"
			);
			assert_eq!(hunt.stage, Stage::Aligning);
			let mut room = crate::dev::drawn_room::kitchen();
			room.eye_height = 1.45;
			assert!(
				read_room(&hunt, &room),
				"the cold camera charts its first picture"
			);
			assert!(
				!hunt.waiting_for_camera_room(),
				"a charted room ends the wait at once, with two seconds left"
			);
			let mut tries = 0;
			while hunt.stage == Stage::Aligning {
				let place = hunt
					.practice
					.as_ref()
					.expect("the cue knows its place")
					.direction;
				at += step;
				hold(&hunt, tilted(place.yaw(), place.pitch(), 0.0), at);
				hunt.tick(step);
				tries += 1;
				assert!(tries < 5, "the charted place never came into view");
			}
			assert!(
				hunt.acquiring_grid_for < PRACTICE_GRID_WAIT_SECONDS,
				"the wait did not run to its bound: {} s",
				hunt.acquiring_grid_for
			);
			let cue = hunt.practice.as_ref().expect("the admitted cue");
			assert!(
				cue.plan.is_surveyed(),
				"the stray stands in the room that arrived"
			);
			assert!(matches!(hunt.stage, Stage::Tracing(_)));
		});
	}

	#[test]
	fn only_a_live_camera_reading_a_ground_room_waits_for_a_first_picture() {
		let walker = one_of_each_gait()
			.into_iter()
			.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
			.expect("a walker");
		let flier = one_of_each_gait()
			.into_iter()
			.find(|nft| nft.collection.vessel().gait() == Gait::Air)
			.expect("a flier");
		let mut hunt = practice_hunt(walker, 7);
		hunt.started = true;
		assert!(
			!hunt.practice_waits_for_grid(),
			"a practice with no session places its stray at once"
		);
		hunt.shared.active.set(true);
		hunt.shared.live.borrow_mut().camera = true;
		assert!(
			!hunt.practice_waits_for_grid(),
			"a camera with no depth reader does not wait for a room"
		);
		hunt.shared.live.borrow_mut().can_read_depth = true;
		assert!(
			hunt.practice_waits_for_grid(),
			"a live depth-reading camera on a walker waits for its first picture"
		);
		hunt.shared.live.borrow_mut().camera = false;
		assert!(
			!hunt.practice_waits_for_grid(),
			"a session without the picture reads no depth to wait for"
		);
		hunt.shared.live.borrow_mut().camera = true;
		hunt.room = Some(crate::dev::drawn_room::kitchen());
		assert!(
			!hunt.practice_waits_for_grid(),
			"a room drawn by hand is already read"
		);

		let mut air = practice_hunt(flier, 7);
		air.started = true;
		air.shared.active.set(true);
		{
			let mut live = air.shared.live.borrow_mut();
			live.camera = true;
			live.can_read_depth = true;
		}
		assert!(!air.practice_waits_for_grid(), "a flier keeps its own air");
	}

	#[test]
	fn a_practice_re_hangs_a_corrected_first_heading_before_its_light() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			for (first, from_sensor) in [
				// The first normal frame of a cold session, raised and
				// rolled, before AR has settled on where the room is.
				(tilted(2.7, radians(40.0), radians(22.0)), false),
				// The rotation sensor's first answer, then AR's.
				(tilted(2.2, radians(48.0), radians(-14.0)), true),
			] {
				let mut hunt = practice_hunt(nft, 7);
				hunt.size_override = Some(LANDSCAPE);
				if from_sensor {
					turn(&hunt, first, 0.0);
				} else {
					hold(&hunt, first, 0.0);
				}
				hunt.begin();
				hunt.tick(0.1);
				assert_eq!(hunt.stage, Stage::Aligning, "the first pose cannot see it");

				// The heading the session settles on is far from the first
				// one: the stale place is behind the phone, which is the
				// endless "turn the phone" the player saw.
				let settled = tilted(-0.4, -0.02, radians(6.0));
				hold(&hunt, settled, 0.6);
				let cue = hunt.practice.as_ref().expect("the cue knew a place");
				let stale = NextLight::of(&hunt.lens(), &place_trace(cue.direction));
				assert!(
					matches!(stale, NextLight::Left | NextLight::Right),
					"the first heading put the place off the side: {stale:?}"
				);

				// A stationary phone keeps sending the settled pose. The
				// stray, with its controls, must still be out in five
				// wall-clock seconds.
				let mut real = 0.0;
				let mut at = 0.6;
				while hunt.stage != Stage::Fighting {
					at += 0.1;
					hold(&hunt, settled, at);
					hunt.tick(0.1);
					real += 0.125;
					assert!(
						real < 5.0,
						"a corrected heading never found the stray after {real:.2} s: {:?}",
						hunt.stage
					);
				}
				assert!(
					hunt.arena
						.controller
						.as_ref()
						.is_some_and(|controller| !controller.plays_itself()),
					"the fight is here with the player's own controls"
				);
				eprintln!(
					"corrected heading from {}: the stray and controls after {real:.2} real s",
					if from_sensor {
						"the rotation sensor"
					} else {
						"the first AR frame"
					}
				);
			}
		});
	}

	#[test]
	fn a_practice_recovers_from_a_level_first_heading_during_the_hold() {
		let owner = Owner::new();
		owner.with(|| {
			for size in [(390.0, 844.0), LANDSCAPE] {
				for nft in one_of_each_gait() {
					let mut hunt = practice_hunt(nft, 7);
					hunt.size_override = Some(size);
					let first = tilted(2.7, 0.0, 0.0);
					hold(&hunt, first, 0.0);
					hunt.begin();
					hunt.tick(0.1);
					hold(&hunt, first, 0.1);
					hunt.tick(0.1);
					let Stage::Tracing(trace) = &hunt.stage else {
						panic!("the first level pose should see and start filling the light");
					};
					assert!(trace.fill() > 0.0 && trace.caught() == 0);
					let stale = hunt.practice.as_ref().unwrap().direction;

					let corrected = tilted(-0.4, -0.02, radians(6.0));
					hold(&hunt, corrected, 0.2);
					assert!(
						!on_screen(&hunt, stale),
						"the stale place is behind the phone"
					);
					hunt.tick(0.1);
					let acquired = hunt.practice.as_ref().unwrap().direction;
					assert!(
						on_screen(&hunt, acquired),
						"the corrected pose sees the stray"
					);

					// A second large turn during the hold leaves the accepted
					// place fixed. Return to the light and use the live controls.
					hold(&hunt, first, 0.3);
					hunt.tick(0.1);
					assert_eq!(hunt.practice.as_ref().unwrap().direction, acquired);
					let mut real = 0.5;
					let mut at = 0.3;
					while hunt.stage != Stage::Fighting {
						at += 0.1;
						hold(&hunt, corrected, at);
						hunt.tick(0.1);
						real += 0.125;
						assert!(real < 5.0, "still {:?} after {real:.2}s", hunt.stage);
					}
					let controller = hunt.arena.controller.as_mut().unwrap();
					assert!(!controller.plays_itself());
					let spawn = controller.sim().pose().position;
					controller.press();
					assert!(on_screen(&hunt, spawn));
					hold(&hunt, corrected, at + 0.1);
					hunt.tick(0.1);
					let log = hunt.arena.controller.as_ref().unwrap().log();
					assert!(log.inputs.iter().any(|input| input.fire));
					eprintln!("corrected level heading in {size:?}: fight after {real:.2}s");
				}
			}
		});
	}

	#[test]
	fn a_phone_can_find_the_sigil_then_face_the_husk_without_skipping() {
		let owner = Owner::new();
		owner.with(|| {
			for (seed, nft) in market_listings().into_iter().take(5).enumerate() {
				let props = HuntViewProps {
					brief: HuntBrief {
						nft,
						seed: seed as i64,
						loadout: HuntLoadout::BORROWED,
						sighting_id: Some(seed as i64 + 1),
						guest: None,
					},
					difficulty: Difficulty::default(),
					autoplay: false,
					on_finished: Arc::new(|_, _| {}),
					on_difficulty: None,
					on_practice: None,
				};
				let mut hunt = HuntState::new(&props);
				point(&hunt, Vec3::from_angles(2.8, 0.0), 0.0);
				hunt.begin();
				hunt.tick(1.0 / 30.0);
				let mut ticks = 0;
				while let Stage::Tracing(trace) = &hunt.stage {
					assert!(ticks < 4000, "seed {seed} never found its sigil");
					let target = trace.direction_of(trace.caught());
					point(&hunt, target, f64::from(ticks) / 30.0);
					hunt.tick(1.0 / 30.0);
					ticks += 1;
				}
				assert_eq!(hunt.stage, Stage::Fighting);
				let controller = hunt.arena.controller.as_ref().unwrap();
				assert!(!controller.plays_itself());
				let target = controller.sim().pose().direction();
				point(&hunt, target, f64::from(ticks) / 30.0);
				let lens = hunt.lens();
				let (x, y) = lens
					.place(target)
					.expect("the husk is in front of the phone");
				assert!((x - lens.width / 2.0).abs() < 0.01);
				assert!((y - lens.height / 2.0).abs() < 0.01);
			}
		});
	}

	/// Whether `direction` projects inside the phone's picture, with a
	/// margin for the light's own ring.
	fn on_screen(hunt: &HuntState, direction: Vec3) -> bool {
		let lens = hunt.lens();

		lens.place(direction).is_some_and(|(x, y)| {
			(VIEW_EDGE_MARGIN * lens.width..=lens.width * (1.0 - VIEW_EDGE_MARGIN)).contains(&x)
				&& (VIEW_EDGE_MARGIN * lens.height..=lens.height * (1.0 - VIEW_EDGE_MARGIN))
					.contains(&y)
		})
	}

	/// The first common or uncommon listing of each way a husk gets about.
	fn one_of_each_gait() -> Vec<reapers_rules::Nft> {
		let mut found = Vec::new();
		for gait in [Gait::Ground, Gait::Air] {
			if let Some(nft) = strays()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == gait)
			{
				found.push(nft);
			}
		}
		assert_eq!(found.len(), 2, "the strays cover the floor and the air");
		found
	}

	#[test]
	fn a_practice_stray_is_out_in_front_within_five_real_seconds_at_phone_frame_rates() {
		let owner = Owner::new();
		owner.with(|| {
			// The observed phone renderer draws at about eight to twelve
			// frames a second; a stall is told no more than a tenth of a
			// second, so eight frames a second lose a fifth of the clock.
			for &(frame, real_frame) in &[
				(0.1, 0.125),
				(1.0 / 12.0, 1.0 / 12.0),
				(1.0 / 30.0, 1.0 / 30.0),
			] {
				for nft in one_of_each_gait() {
					for seed in [0_i64, 7, 23] {
						let mut hunt = practice_hunt(nft, seed);
						level(&hunt, Vec3::from_angles(0.0, 0.0), 0.0);
						hunt.begin();
						let mut real = 0.0;
						let mut drawn_frame = 0_u64;
						while hunt.stage != Stage::Fighting {
							// A hand that has not settled: four degrees off
							// the light, swaying slowly enough to keep
							// filling.
							let sway = if drawn_frame % 2 == 0 {
								0.25 * frame
							} else {
								-0.25 * frame
							};
							level(
								&hunt,
								Vec3::from_angles(0.07 + sway, -0.02 + sway * 0.5),
								(drawn_frame + 1) as f64 * frame,
							);
							hunt.tick(frame);
							real += real_frame;
							drawn_frame += 1;
							assert!(
								real < 5.0,
								"{nft:?} seed {seed} at {:.0} fps has not shown its husk after {real:.2} s: {:?}",
								1.0 / real_frame,
								hunt.stage
							);
						}
						let cue = hunt.practice.as_ref().expect("a practice hangs its cue");
						let lens = hunt.lens();
						let husk = hunt.arena.controller.as_ref().unwrap().sim().pose();
						let (x, y) = lens
							.place_point(husk.position)
							.expect("the husk is in front of the phone");
						assert!(
							x > 0.0 && x < lens.width && y > 0.0 && y < lens.height,
							"{nft:?} seed {seed}: the husk is off the picture at ({x:.0}, {y:.0})"
						);
						assert!(
							(husk.yaw() - cue.direction.yaw()).abs() < radians(0.1),
							"{nft:?} seed {seed}: the husk came out away from its light"
						);
						eprintln!(
							"practice {nft:?} seed {seed} at {:.0} fps: {real:.2} real s, husk at ({x:.0}, {y:.0}) of {:.0}x{:.0}",
							1.0 / real_frame,
							lens.width,
							lens.height
						);
						// It gathers over about a second; it is still where
						// the phone is looking once it is whole. The phone
						// keeps sending frames, as a held phone does.
						let aim = Vec3::from_angles(0.07, -0.02);
						let mut at = (drawn_frame + 1) as f64 * frame;
						for _ in 0..(1.2 / frame).ceil() as usize {
							level(&hunt, aim, at);
							at += frame;
							hunt.tick(frame);
							real += real_frame;
						}
						assert!(
							real < 5.0,
							"{nft:?} seed {seed}: the whole husk took {real:.2} real seconds"
						);
						let husk = hunt.arena.controller.as_ref().unwrap().sim().pose();
						let lens = hunt.lens();
						let (x, y) = lens
							.place_point(husk.position)
							.expect("the gathered husk is in front of the phone");
						eprintln!(
							"practice {nft:?} seed {seed} at {:.0} fps: whole after {real:.2} real s, husk at ({x:.0}, {y:.0}) of {:.0}x{:.0}",
							1.0 / real_frame,
							lens.width,
							lens.height
						);
						assert!(
							x > 0.0 && x < lens.width && y > 0.0 && y < lens.height,
							"{nft:?} seed {seed}: the gathered husk left the picture at ({x:.0}, {y:.0})"
						);
						assert!(
							hunt.arena
								.controller
								.as_ref()
								.unwrap()
								.sim()
								.plan()
								.eye_height()
								> 0.0,
							"{nft:?} seed {seed}: the husk has a floor"
						);
					}
				}
			}
		});
	}

	#[test]
	fn a_practice_shows_its_stray_and_controls_within_five_seconds_in_either_landscape_hold() {
		let owner = Owner::new();
		owner.with(|| {
			// A hand holding the phone in landscape, tilted either way. The
			// camera's own picture and the overlay share this pose.
			for roll in [radians(-12.0), radians(12.0)] {
				for nft in one_of_each_gait() {
					for seed in [0_i64, 7, 23] {
						for &(frame, real_frame) in &[
							(0.1, 0.125),
							(1.0 / 12.0, 1.0 / 12.0),
							(1.0 / 30.0, 1.0 / 30.0),
						] {
							let mut hunt = practice_hunt(nft, seed);
							hunt.size_override = Some(LANDSCAPE);
							let aim = tilted(0.0, -0.03, roll);
							hold(&hunt, aim, 0.0);
							hunt.begin();
							let mut real = 0.0;
							let mut at = 0.0;
							while hunt.stage != Stage::Fighting {
								at += frame;
								hold(&hunt, aim, at);
								hunt.tick(frame);
								real += real_frame;
								assert!(
									real < 5.0,
									"{nft:?} seed {seed} rolled {:.0}° at {:.0} fps is still {:?} after {real:.2} s",
									roll.to_degrees(),
									1.0 / real_frame,
									hunt.stage
								);
							}
							let Some(controller) = hunt.arena.controller.as_ref() else {
								panic!("{nft:?} seed {seed}: no fight with its controls");
							};
							assert!(
								!controller.plays_itself(),
								"{nft:?} seed {seed}: the player's controls, not the rules' player"
							);
							// The whole creature, not a gathering shimmer, in
							// the same five wall-clock seconds.
							for _ in 0..(1.2 / frame).ceil() as usize {
								at += frame;
								hold(&hunt, aim, at);
								hunt.tick(frame);
								real += real_frame;
							}
							assert!(
								real < 5.0,
								"{nft:?} seed {seed} rolled {:.0}°: the whole husk took {real:.2} s",
								roll.to_degrees()
							);
							let lens = hunt.lens();
							let controller = hunt
								.arena
								.controller
								.as_ref()
								.expect("the fight is still here");
							let husk = controller.sim().pose();
							let (x, y) = lens
								.place_point(husk.position)
								.expect("the whole husk is in front of the phone");
							assert!(
								x > 0.0 && x < lens.width && y > 0.0 && y < lens.height,
								"{nft:?} seed {seed} rolled {:.0}°: the husk is off the {}x{} picture at ({x:.0}, {y:.0})",
								roll.to_degrees(),
								lens.width,
								lens.height
							);
							assert!(
								controller.sim().plan().eye_height() > 0.0,
								"{nft:?} seed {seed}: the husk has a floor"
							);
							eprintln!(
								"landscape {:.0}° roll, {nft:?} seed {seed} at {:.0} fps: whole after {real:.2} real s, husk at ({x:.0}, {y:.0}) of {:.0}x{:.0}",
								roll.to_degrees(),
								1.0 / real_frame,
								lens.width,
								lens.height
							);
						}
					}
				}
			}
		});
	}

	#[test]
	fn a_vertical_practice_asks_for_level_and_recovers_at_once() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			hunt.size_override = Some(LANDSCAPE);
			let ceiling = tilted(0.4, radians(86.0), radians(8.0));
			hold(&hunt, ceiling, 0.0);
			hunt.begin();
			hunt.tick(0.1);
			assert_eq!(
				hunt.stage,
				Stage::Aligning,
				"a phone pointed at the ceiling has no heading to hang a light on"
			);
			assert_eq!(
				aligning_line(words(), &hunt),
				words().practice_find_level(),
				"the screen says to level the phone, not to turn at a tremor"
			);

			// Pointed back into the room, the place is in view on the very
			// next frame, not after a search.
			let room = tilted(0.4, -0.02, radians(8.0));
			let mut at = 0.2;
			let mut real = 0.125;
			hold(&hunt, room, at);
			hunt.tick(0.1);
			assert!(
				matches!(hunt.stage, Stage::Tracing(_)),
				"a level hold hangs the light at once: {:?}",
				hunt.stage
			);
			while hunt.stage != Stage::Fighting {
				at += 0.1;
				hold(&hunt, room, at);
				hunt.tick(0.1);
				real += 0.125;
				assert!(
					real < 5.0,
					"the stray did not come out after {real:.2} s: {:?}",
					hunt.stage
				);
			}
			eprintln!("ceiling to a level hold: the fight after {real:.2} real s");
		});
	}

	#[test]
	fn a_practice_with_a_stale_ceiling_pose_can_enter_a_visible_fight() {
		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let hunt = Rc::new(RefCell::new(practice_hunt(one_of_each_gait()[0], 7)));
		CURRENT.with_borrow_mut(|current| *current = Some(Rc::clone(&hunt)));
		let brief = hunt.borrow().brief;
		let owner = Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					hunt_view(&HuntViewProps {
						brief,
						difficulty: Difficulty::default(),
						autoplay: false,
						on_finished: Arc::new(|_, _| {}),
						on_difficulty: None,
						on_practice: None,
					})
				})
			},
			LANDSCAPE.0 as f32,
			LANDSCAPE.1 as f32,
		)
		.expect("the practice mounts");
		hunt.borrow_mut().size_override = Some(LANDSCAPE);
		tester.tap(&Finder::test_id("hunt-begin")).unwrap();
		let ceiling = tilted(0.4, radians(86.0), radians(8.0));
		hold(&hunt.borrow(), ceiling, 0.0);
		hunt.borrow().shared.live.borrow_mut().camera = true;
		hunt.borrow_mut().tick(0.1);
		tester.pump();
		let skip = Finder::test_id("hunt-skip");
		assert!(tester.find(&skip).is_err());

		{
			let mut hunt = hunt.borrow_mut();
			for _ in 0..101 {
				hunt.tick(0.1);
			}
			assert_eq!(hunt.shared.live.borrow().world_tracking(), Some(false));
			assert_eq!(hunt.stage, Stage::Aligning);
		}
		tester.pump();
		tester.tap(&skip).expect("an aligning hunt offers a way in");
		let spawn = {
			let mut hunt = hunt.borrow_mut();
			assert_eq!(hunt.stage, Stage::Fighting);
			let spawn = hunt
				.arena
				.controller
				.as_ref()
				.unwrap()
				.sim()
				.pose()
				.position;
			assert!(on_screen(&hunt, spawn - hunt.lens().eye));
			assert!(hunt.shared.live.borrow().camera);
			hunt.tick(0.1);
			spawn
		};
		tester.pump();
		tester.tap(&Finder::test_id("hunt-fire")).unwrap();

		let mut hunt = hunt.borrow_mut();
		let before = hunt.lens().pose.forward;
		hunt.gesture(Gesture::Drag { dx: 16.0, dy: 0.0 });
		hold(&hunt, ceiling, 12.0);
		hunt.tick(0.1);
		assert!(hunt.lens().pose.forward.angle_to(before) > 0.01);
		assert!(on_screen(&hunt, spawn - hunt.lens().eye));
		let controller = hunt.arena.controller.as_ref().unwrap();
		assert_eq!(controller.pause_status(), PauseStatus::Playing);
		assert!(controller.log().inputs.iter().any(|input| input.fire));
	}

	#[test]
	fn a_practice_hold_cannot_finish_after_tilting_above_the_spawn() {
		let owner = Owner::new();
		owner.with(|| {
			let mut hunt = practice_hunt(one_of_each_gait()[0], 7);
			hunt.size_override = Some(LANDSCAPE);
			hunt.shared.live.borrow_mut().fov = Some(radians(24.0));
			let spawn = hunt.practice_cue(ArPose::AHEAD).unwrap().direction;
			let first = tilted(spawn.yaw(), spawn.pitch() + radians(10.0), 0.0);
			hold(&hunt, first, 0.0);
			hunt.begin();
			hunt.tick(0.1);
			hold(&hunt, first, 0.1);
			hunt.tick(0.1);
			let Stage::Tracing(trace) = &hunt.stage else {
				panic!("the first pose sees the stray");
			};
			assert!(trace.fill() > 0.0);

			let high = tilted(spawn.yaw(), spawn.pitch() + radians(15.0), 0.0);
			hold(&hunt, high, 0.2);
			assert!(trace.rests_on(hunt.lens().pose.forward));
			assert!(!on_screen(&hunt, spawn));
			for frame in 3..12 {
				hold(&hunt, high, f64::from(frame) * 0.1);
				hunt.tick(0.1);
			}
			let Stage::Tracing(trace) = &hunt.stage else {
				panic!("an offscreen stray finished its hold: {:?}", hunt.stage);
			};
			assert_eq!(
				scan_line(words(), &hunt, trace),
				words().practice_find_down()
			);

			for frame in 12..22 {
				if hunt.stage == Stage::Fighting {
					break;
				}
				hold(&hunt, first, f64::from(frame) * 0.1);
				hunt.tick(0.1);
			}
			assert_eq!(hunt.stage, Stage::Fighting);
			let spawn = hunt
				.arena
				.controller
				.as_ref()
				.unwrap()
				.sim()
				.pose()
				.position;
			assert!(on_screen(&hunt, spawn - hunt.lens().eye));
		});
	}

	#[test]
	fn a_practice_with_no_platform_draws_its_stray_out_from_the_drag() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			hunt.size_override = Some(LANDSCAPE);
			hunt.begin();
			hunt.shared.live.borrow_mut().expect_platform();
			// The platform has its say and says nothing: the drag takes
			// over, from where the view stood.
			let mut real = 0.0;
			while hunt.shared.live.borrow().sensor() == Sensor::Waiting {
				hunt.tick(0.1);
				real += 0.125;
				assert!(real < 5.0, "the drag never took over");
			}
			assert_eq!(hunt.shared.live.borrow().sensor(), Sensor::Missing);
			assert!(
				matches!(hunt.stage, Stage::Tracing(_)),
				"a level drag hangs the light at once: {:?}",
				hunt.stage
			);
			while hunt.stage != Stage::Fighting {
				hunt.tick(0.1);
				real += 0.125;
				assert!(
					real < 5.0,
					"the drag never drew the stray out after {real:.2} s: {:?}",
					hunt.stage
				);
			}
			eprintln!("no platform, dragging: the fight after {real:.2} real s");
			for _ in 0..12 {
				hunt.tick(0.1);
				real += 0.125;
			}
			let husk = hunt.arena.controller.as_ref().unwrap().sim().pose();
			assert!(on_screen(&hunt, husk.position));
			assert!(real < 5.0, "the whole stray took {real:.2} real s");
		});
	}

	#[test]
	fn a_narrow_landscape_lens_names_the_way_and_shows_the_stray_once_there() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			hunt.size_override = Some(LANDSCAPE);
			// A landscape camera crop: 32 degrees tall, narrower than the
			// 62-degree lens a hunt with no picture draws itself with.
			hunt.shared.live.borrow_mut().fov = Some(radians(32.0));
			let high = tilted(0.7, radians(14.0), radians(-9.0));
			hold(&hunt, high, 0.0);
			hunt.begin();
			hunt.tick(0.1);
			assert_eq!(hunt.stage, Stage::Aligning);
			let lens = hunt.lens();
			assert!(
				(lens.fov - radians(32.0)).abs() < 1e-9,
				"the hunt draws through the camera's own lens: {}",
				lens.fov
			);
			let cue = hunt.practice.as_ref().expect("the cue knows its place");
			let next = NextLight::of(&lens, &place_trace(cue.direction));
			assert!(
				matches!(next, NextLight::Down),
				"a narrow landscape picture names the floor below it: {next:?}"
			);
			assert_eq!(
				aligning_line(words(), &hunt),
				words().practice_find_down(),
				"the panel says to lower the phone"
			);

			// Lowered onto the place, the light hangs on the next frame and
			// the stray is whole inside the same five seconds.
			let aim = tilted(cue.direction.yaw(), cue.direction.pitch(), radians(-9.0));
			let mut at = 0.2;
			let mut real = 0.125;
			hold(&hunt, aim, at);
			hunt.tick(0.1);
			assert!(
				matches!(hunt.stage, Stage::Tracing(_)),
				"the lowered phone hangs the light at once: {:?}",
				hunt.stage
			);
			while hunt.stage != Stage::Fighting {
				at += 0.1;
				hold(&hunt, aim, at);
				hunt.tick(0.1);
				real += 0.125;
				assert!(
					real < 5.0,
					"the narrow lens never showed the stray after {real:.2} s: {:?}",
					hunt.stage
				);
			}
			eprintln!("a 32° landscape lens: the fight after {real:.2} real s");
		});
	}

	#[test]
	fn the_platforms_heading_and_roll_are_read_in_the_games_own_axes() {
		use crate::hunt::pose::pose_of;

		for (yaw, pitch, roll) in [
			(2.9, 0.3, -0.5),
			(-2.7, -0.2, 1.2),
			(0.0, 0.0, 0.0),
			(1.1, radians(40.0), radians(-14.0)),
		] {
			let pose = tilted(yaw, pitch, roll);
			let read = pose_of(rotation_of(pose)).expect("a finite unit rotation");
			// The platform carries the rotation as `f32`: a millionth of a
			// unit is the same direction.
			assert!(
				(read.forward - pose.forward).length() < 1e-6,
				"forward {read:?} against {pose:?}"
			);
			assert!(
				(read.up - pose.up).length() < 1e-6,
				"up {read:?} against {pose:?}"
			);
			assert!(
				(read.right - pose.right).length() < 1e-6,
				"right {read:?} against {pose:?}"
			);
		}
	}

	#[test]
	fn a_practice_waiting_for_a_usable_hold_points_the_way_then_draws_out() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			level(&hunt, Vec3::from_angles(0.0, radians(28.0)), 0.0);
			hunt.begin();
			for _ in 0..20 {
				hunt.tick(0.1);
			}
			assert_eq!(
				hunt.stage,
				Stage::Aligning,
				"an upward phone is not asked to find a floor husk at once"
			);
			let cue = hunt.practice.as_ref().expect("the cue knows where it is");
			let view = hunt.lens().pose.forward;
			assert!(
				cue.direction.pitch() < view.pitch(),
				"the cue is below the upward phone"
			);
			assert_eq!(
				practice_find_words(words(), NextLight::Down, false),
				words().practice_find_down(),
				"the screen says to lower the phone"
			);
			let next = NextLight::of(&hunt.lens(), &place_trace(cue.direction));
			assert!(
				matches!(next, NextLight::Down),
				"the stray's own place is named below the upward phone: next {next:?}, place {:?}, forward {:?}",
				cue.direction,
				hunt.lens().pose.forward
			);

			// Lowered to a normal hold, the light is in view and the stray
			// comes out inside the same five seconds.
			level(&hunt, Vec3::from_angles(0.0, 0.0), 2.0);
			let mut real = 0.0;
			while hunt.stage != Stage::Fighting {
				hunt.tick(0.1);
				real += 0.125;
				assert!(real < 5.0, "the stray did not come out: {:?}", hunt.stage);
			}
			eprintln!("upward phone, then a usable hold: {real:.2} real s to the fight");
		});
	}

	#[test]
	fn a_normal_hunt_keeps_its_seeded_sigil_and_starts_on_a_light_in_view() {
		let owner = Owner::new();
		owner.with(|| {
			let families: Vec<_> = market_listings()
				.into_iter()
				.filter(|nft| nft.serial == 1)
				.collect();
			assert_eq!(families.len(), 5, "one listing from every family");
			for nft in families {
				for seed in [0_i64, 7, 23] {
					let mut hunt = HuntState::new(&HuntViewProps {
						brief: HuntBrief {
							nft,
							seed,
							loadout: HuntLoadout::BORROWED,
							sighting_id: Some(1),
							guest: None,
						},
						difficulty: Difficulty::default(),
						autoplay: false,
						on_finished: Arc::new(|_, _| {}),
						on_difficulty: None,
						on_practice: None,
					});
					level(&hunt, Vec3::from_angles(0.0, 0.0), 0.0);
					hunt.begin();
					hunt.tick(0.1);
					let Stage::Tracing(trace) = &hunt.stage else {
						panic!("{nft:?} seed {seed} has no sigil: {:?}", hunt.stage);
					};
					let seeded = hunt.sigil();
					let mut shown = trace.sigil.lights.clone();
					let mut wanted = seeded.lights.clone();
					let sort = |lights: &mut Vec<SigilLight>| {
						lights.sort_by(|a, b| {
							a.yaw.total_cmp(&b.yaw).then(a.pitch.total_cmp(&b.pitch))
						});
					};
					sort(&mut shown);
					sort(&mut wanted);
					assert_eq!(
						shown, wanted,
						"{nft:?} seed {seed}: a normal hunt keeps every seeded light"
					);
					assert_eq!(
						trace.sigil.crossings(),
						seeded.crossings(),
						"{nft:?} seed {seed}: a normal hunt keeps its shape"
					);
					assert!(
						on_screen(&hunt, trace.direction_of(0)),
						"{nft:?} seed {seed}: the first light is not in a level phone's picture: {:?} in {:?}",
						trace.direction_of(0),
						hunt.lens()
					);
				}
			}
		});
	}

	#[test]
	fn an_upward_phone_is_told_where_a_floor_sigil_starts() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = market_listings()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = HuntState::new(&HuntViewProps {
				brief: HuntBrief {
					nft,
					seed: 7,
					loadout: HuntLoadout::BORROWED,
					sighting_id: Some(1),
					guest: None,
				},
				difficulty: Difficulty::default(),
				autoplay: false,
				on_finished: Arc::new(|_, _| {}),
				on_difficulty: None,
				on_practice: None,
			});
			level(&hunt, Vec3::from_angles(0.0, radians(25.0)), 0.0);
			hunt.begin();
			hunt.tick(0.1);
			let Stage::Tracing(trace) = &hunt.stage else {
				panic!("the sigil still hangs: {:?}", hunt.stage);
			};
			assert!(
				matches!(NextLight::of(&hunt.lens(), trace), NextLight::Down),
				"a level-looking phone names the floor below it: next {:?}, first {:?}, forward {:?}",
				NextLight::of(&hunt.lens(), trace),
				trace.direction_of(0),
				hunt.lens().pose.forward
			);
		});
	}

	#[test]
	fn a_practice_stands_its_stray_on_the_floor_the_phone_read() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let vessel = nft.collection.vessel();
			let room = crate::dev::drawn_room::kitchen();
			let mut hunt = practice_hunt(nft, 7);
			level(&hunt, Vec3::from_angles(0.0, 0.0), 0.0);
			hunt.begin();
			// A phone that has already read the room: the plan carries its
			// floor and its furniture, and the grid carries the cells the
			// husk walks.
			*hunt.shared.survey.borrow_mut() = Some(room.survey(vessel));
			if let Some(grid) = hunt.shared.grid.borrow_mut().as_mut() {
				crate::dev::drawn_room::read_grid(&room, grid);
			}
			hunt.tick(0.1);
			let cue = hunt.practice.as_ref().expect("a practice cue");
			assert!(cue.plan.is_surveyed(), "the plan uses the room read");
			assert!(
				(cue.plan.eye_height() - room.eye_height).abs() < 0.02,
				"the cue uses the measured floor: {} against {}",
				cue.plan.eye_height(),
				room.eye_height
			);
			assert!(
				cue.direction.pitch() < 0.0,
				"a walker's light is on the floor side of the horizon"
			);
			if hunt.stage == Stage::Aligning {
				// A tight room can put the stray's place below a level view;
				// look at it, as the panel asks, and the one light follows.
				let place = cue.direction;
				level(&hunt, place, 2.0);
			}
			let mut frames = 0;
			while hunt.stage != Stage::Fighting {
				hunt.tick(0.1);
				frames += 1;
				assert!(
					frames < 40,
					"the stray did not come out in five real seconds at eight frames a second: {:?}",
					hunt.stage
				);
			}
			let sim = hunt.arena.controller.as_ref().unwrap().sim();
			let admitted = hunt.practice.as_ref().unwrap();
			assert!(
				sim.plan().knows_room(),
				"the stray walks the room the phone read"
			);
			assert!(
				sim.plan() == &admitted.plan,
				"the cue admitted the walking grid"
			);
			assert!(
				(sim.plan().eye_height() - room.eye_height).abs() < 0.02,
				"the fight keeps the floor the cue stood on"
			);
			let husk = sim.pose();
			assert_eq!(husk.position, admitted.position);
			assert!(
				(husk.position.y - (vessel.half_height() * husk.scale - room.eye_height)).abs()
					< 0.05,
				"the husk's middle is half a body above the floor"
			);
		});
	}

	#[test]
	fn a_practice_keeps_the_spawn_its_light_admitted_when_depth_arrives_during_the_hold() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()[0];
			let mut hunt = practice_hunt(nft, 7);
			hunt.size_override = Some(LANDSCAPE);
			hunt.arena = Arena::new(HUNT, nft.collection.vessel(), &nft, 2.0, true);
			let eye = [1.0, 1.4, -0.6];
			let aim = tilted(0.0, -0.02, 0.0);
			hold_at(&hunt, aim, eye, 0.0);
			hunt.begin();
			hunt.tick(0.1);
			hold_at(&hunt, aim, eye, 0.1);
			hunt.tick(0.1);
			let Stage::Tracing(trace) = &hunt.stage else {
				panic!("the unscanned room admits a stray");
			};
			assert!(trace.fill() > 0.0 && trace.caught() == 0);
			let admitted = hunt.practice.as_ref().unwrap().plan.clone();
			let spawn = hunt.sim(admitted.clone()).unwrap().pose();
			assert!(!admitted.is_surveyed());

			let mut room = crate::dev::drawn_room::kitchen();
			room.eye_height = 2.1;
			let picture = room.picture(0.0, -35.0);
			let mut survey = hunt.shared.survey.borrow_mut();
			let mut grid = hunt.shared.grid.borrow_mut();
			assert!(
				survey
					.as_mut()
					.unwrap()
					.add_with_grid(&picture, grid.as_mut())
			);
			assert_eq!(grid.as_ref().unwrap().frames(), 1);
			hunt.shared.room_frame.set(Some([0.5, 0.2, 0.3]));
			drop(grid);
			drop(survey);

			for frame in 2..10 {
				if hunt.stage == Stage::Fighting {
					break;
				}
				hold_at(&hunt, aim, eye, f64::from(frame) * 0.1);
				hunt.tick(0.1);
			}
			let controller = hunt.arena.controller.as_ref().expect("the light caught");
			assert!(
				controller.log().plan == admitted,
				"the late scan changed the logged plan"
			);
			assert_eq!(controller.sim().pose(), spawn);
			assert_eq!(hunt.lens().eye, Vec3::ZERO);
			assert!(on_screen(&hunt, spawn.position));
		});
	}

	/// A camera-free practice plays the same graveyard the view puts in
	/// front of the phone: its light, its cue and the fight all name one
	/// plan and one grid.
	#[test]
	fn a_camera_free_practice_plays_the_graveyard_it_is_drawn_in() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			hunt.begin();
			turn(&hunt, tilted(0.0, -0.2, 0.0), 0.0);
			hunt.tick(0.1);
			let (target, expected) = {
				let cue = hunt.practice.as_ref().expect("a practice cue");
				assert!(
					cue.plan.knows_room(),
					"the stray is drawn out on the graveyard's stone"
				);
				let grid = cue.plan.room.as_ref().unwrap();
				assert_eq!(
					i32::from(grid.eye_height_centimetres),
					cue.plan.eye_centimetres,
					"the plan and the grid share the floor"
				);
				(cue.direction, cue.plan.clone())
			};
			let terrain = hunt.terrain.as_ref().expect("stone to draw");
			assert_eq!(
				terrain.grid(),
				expected.room.as_ref().unwrap(),
				"the drawn stone is the cue's grid"
			);

			let mut at = 0.1;
			let mut frames = 0;
			while hunt.stage != Stage::Fighting {
				at += 0.1;
				turn(&hunt, tilted(target.yaw(), target.pitch(), 0.0), at);
				hunt.tick(0.1);
				frames += 1;
				assert!(frames < 40, "the stray never came out: {:?}", hunt.stage);
			}

			let controller = hunt.arena.controller.as_ref().expect("the fight");
			assert_eq!(
				controller.sim().plan(),
				&expected,
				"the fight is the plan the light admitted"
			);
			assert_eq!(
				hunt.terrain.as_ref().map(VirtualRoom::grid),
				expected.room.as_ref(),
				"the fight and the drawn stone are one room"
			);
		});
	}

	/// A flier keeps to its own air: the graveyard's stone is for feet.
	#[test]
	fn a_flying_practice_keeps_the_open_room() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Air)
				.expect("a flier");
			let mut hunt = practice_hunt(nft, 7);
			level(&hunt, Vec3::from_angles(0.0, 0.0), 0.0);
			hunt.begin();
			hunt.tick(0.1);
			let cue = hunt.practice.as_ref().expect("a practice cue");
			assert!(!cue.plan.knows_room());
			assert!(hunt.terrain.is_none());
		});
	}

	/// A camera that has read the room, or one that has only started
	/// showing its picture, is never printed over with the graveyard's
	/// own stone. A grant that arrives late takes the picture, not the
	/// drawn stone.
	#[test]
	fn the_graveyard_is_hidden_by_a_camera_picture_and_by_a_room_it_read() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			turn(&hunt, tilted(0.0, -0.2, 0.0), 0.0);
			hunt.begin();
			hunt.tick(0.1);
			assert!(hunt.graveyard().is_some(), "the camera-free stone");

			hunt.shared.live.borrow_mut().camera = true;
			assert!(
				hunt.graveyard().is_none(),
				"the graveyard is never put over AR"
			);
			hunt.shared.live.borrow_mut().camera = false;
			assert!(hunt.graveyard().is_some());

			let room = crate::dev::drawn_room::kitchen();
			*hunt.shared.survey.borrow_mut() = Some(room.survey(nft.collection.vessel()));
			assert!(
				hunt.graveyard().is_none(),
				"a real scan is never replaced by drawn stone"
			);
		});
	}

	/// A hunt in the drawn kitchen reads its ten pictures one a tick, so the
	/// callback that opens it never exhausts the Wasm guest's fuel, and the
	/// tick after the tenth fights in the room they charted.
	#[test]
	fn a_drawn_room_is_read_one_picture_a_tick_before_it_is_fought_in() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = practice_hunt(nft, 7);
			hunt.room = Some(crate::dev::drawn_room::kitchen());
			hunt.autoplay = true;
			hunt.begin();

			assert_eq!(hunt.stage, Stage::Aligning);
			assert_eq!(
				hunt.shared
					.survey
					.borrow()
					.as_ref()
					.map(RoomSurvey::pictures),
				Some(0),
				"opening the hunt reads no picture"
			);
			assert!(
				hunt.arena.controller.is_none(),
				"the fight waits for the room"
			);
			assert!(
				hunt.acquiring_for == 0.0 && hunt.acquiring_grid_for == 0.0,
				"reading the room is no practice wait"
			);

			for taken in 1..=crate::dev::drawn_room::PICTURES {
				hunt.tick(HuntController::TICK_SECONDS);
				assert_eq!(
					hunt.stage,
					Stage::Aligning,
					"the room is still being read after {taken}"
				);
				assert_eq!(
					hunt.shared
						.survey
						.borrow()
						.as_ref()
						.map(RoomSurvey::pictures),
					Some(taken),
					"one picture each tick"
				);
				assert!(hunt.arena.controller.is_none());
				assert!(
					hunt.acquiring_for == 0.0 && hunt.acquiring_grid_for == 0.0,
					"reading the room is no practice wait"
				);
			}
			assert!(hunt.drawn_scan.is_none(), "ten pictures empty the scan");

			hunt.tick(HuntController::TICK_SECONDS);
			assert_eq!(
				hunt.stage,
				Stage::Fighting,
				"the tick after the tenth fights in the room"
			);
			let plan = hunt
				.arena
				.controller
				.as_ref()
				.expect("the fight")
				.sim()
				.plan();
			assert!(plan.is_surveyed(), "the fight is in the room read");
			assert!(plan.knows_room(), "the walker walks the grid read with it");
			assert_eq!(
				hunt.shared
					.survey
					.borrow()
					.as_ref()
					.map(RoomSurvey::pictures),
				None,
				"the survey is handed to the fight"
			);
		});
	}

	/// A hunt that plays itself on foot has no camera and no sigil: it is
	/// fought in the same graveyard the view draws.
	#[test]
	fn a_camera_free_autoplay_fights_in_the_graveyard() {
		let owner = Owner::new();
		owner.with(|| {
			let nft = one_of_each_gait()
				.into_iter()
				.find(|nft| nft.collection.vessel().gait() == Gait::Ground)
				.expect("a walker");
			let mut hunt = HuntState::new(&HuntViewProps {
				brief: HuntBrief {
					nft,
					seed: 7,
					loadout: HuntLoadout::BORROWED,
					sighting_id: Some(1),
					guest: None,
				},
				difficulty: Difficulty::default(),
				autoplay: true,
				on_finished: Arc::new(|_, _| {}),
				on_difficulty: None,
				on_practice: None,
			});
			hunt.begin();
			// The session is running but its camera has no picture, as on a
			// Seeker that opens orientation only.
			hunt.shared.active.set(true);
			hunt.tick(0.1);
			let controller = hunt.arena.controller.as_ref().expect("the fight");
			assert!(controller.plays_itself());
			assert!(
				!hunt.arena.uses_camera_picture(),
				"with no camera feed the hunt draws its own scene"
			);
			assert_eq!(
				backdrops(&hunt).last(),
				Some(&Backdrop::Transparent),
				"the native host is never asked for a camera that is not there"
			);
			assert!(
				!controller.sim().husk_hidden(),
				"the stray stands in the open at the start"
			);
			let plan = controller.sim().plan();
			assert!(plan.knows_room(), "the walker crosses the stone");
			assert!(!plan.is_whole_circle(), "it keeps to the lane ahead");
			let grid = plan.room.as_ref().expect("a room");
			assert_eq!(i32::from(grid.eye_height_centimetres), plan.eye_centimetres);
			assert_eq!(
				hunt.terrain.as_ref().map(VirtualRoom::grid),
				Some(grid),
				"the autoplay's room is the drawn one"
			);

			// The same hunt on a phone that does deliver a picture draws over
			// it, and losing the picture puts the scene back on its own
			// camera rather than leaving a stale AR origin behind.
			hunt.shared.live.borrow_mut().camera = true;
			hunt.tick(0.1);
			assert!(hunt.arena.uses_camera_picture());
			assert_eq!(backdrops(&hunt).last(), Some(&Backdrop::Camera));
			hunt.shared.live.borrow_mut().camera = false;
			hunt.tick(0.1);
			assert!(!hunt.arena.uses_camera_picture());
			assert_eq!(backdrops(&hunt).last(), Some(&Backdrop::Transparent));
			assert_eq!(hunt.arena.rig.origin(), [0.0; 3]);
		});
	}

	/// Draws what the hunt queued, out of the models the app bundles.
	#[cfg(not(target_arch = "wasm32"))]
	fn shot(hunt: &HuntState, size: (u32, u32)) -> Option<Vec<u8>> {
		use leptoskit_3d::Asset;
		use leptoskit_3d::Renderer;

		let gpu = match leptoskit_3d::Gpu::headless() {
			Ok(gpu) => gpu,
			Err(error) if error.is_unavailable() => {
				eprintln!("skipping the pixel proof: {error}");
				return None;
			}
			Err(error) => panic!("{error}"),
		};
		let mut renderer = Renderer::new(&gpu);
		let world = renderer.world_mut();
		world.apply(hunt.arena.scene.sent());
		for (asset, path) in world.take_loads() {
			let file = format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"));
			let bytes = std::fs::read(&file).unwrap_or_else(|error| panic!("{file}: {error}"));
			world.asset_loaded(asset, Ok(Arc::new(Asset::from_slice(&bytes).unwrap())));
		}
		for _ in 0..2 {
			renderer.advance(1.0 / 60.0);
		}
		Some(
			renderer
				.render_to_rgba(size.0, size.1)
				.expect("the acquired GPU renders the practice scene"),
		)
	}

	#[cfg(not(target_arch = "wasm32"))]
	#[test]
	fn a_practice_husk_is_a_creature_in_a_phones_picture() {
		let owner = Owner::new();
		owner.with(|| {
			// The portrait screen the app is laid out for, and the landscape
			// screen measured on the Saga, tilted either way as a hand holds
			// it.
			for (name, size, viewport, roll) in [
				("portrait", (390_u32, 844_u32), (390.0, 844.0), 0.0),
				("landscape-left", (2280, 1080), LANDSCAPE, radians(-12.0)),
				("landscape-right", (2280, 1080), LANDSCAPE, radians(12.0)),
			] {
				for nft in one_of_each_gait() {
					let mut hunt = practice_hunt(nft, 7);
					hunt.size_override = Some(viewport);
					let aim = tilted(0.0, -0.02, roll);
					hold(&hunt, aim, 0.0);
					hunt.begin();
					let mut at = 0.0;
					let mut frames = 0;
					while hunt.stage != Stage::Fighting {
						at += 0.1;
						hold(&hunt, aim, at);
						hunt.tick(0.1);
						frames += 1;
						assert!(frames < 40, "{name} {nft:?} never drew its stray out");
					}
					// Whole, not a gathering shimmer. The phone keeps sending
					// frames, as a held phone does.
					for _ in 0..12 {
						at += 0.1;
						hold(&hunt, aim, at);
						hunt.tick(0.1);
					}
					let lens = hunt.lens();
					assert!(
						(lens.width - f64::from(size.0)).abs() < 1.0
							&& (lens.height - f64::from(size.1)).abs() < 1.0,
						"{name}: the lens is {}x{}, not the picture's {}x{}",
						lens.width,
						lens.height,
						size.0,
						size.1
					);
					let husk = hunt.arena.controller.as_ref().unwrap().sim().pose();
					let (x, y) = lens
						.place_point(husk.position)
						.expect("the husk is in front of the phone");
					assert!(
						x > 0.0 && x < lens.width && y > 0.0 && y < lens.height,
						"{name} {nft:?}: the husk is off the phone's picture at ({x:.0}, {y:.0})"
					);
					let Some(pixels) = shot(&hunt, size) else {
						return;
					};
					let half_width = (f64::from(size.0) * 0.28) as i32;
					let half_height = (f64::from(size.1) * 0.28) as i32;
					let left = (x as i32 - half_width).max(0);
					let right = (x as i32 + half_width).min(size.0 as i32);
					let top = (y as i32 - half_height).max(0);
					let bottom = (y as i32 + half_height).min(size.1 as i32);
					let mut covered = 0_usize;
					for across in left..right {
						for down in top..bottom {
							let pixel = ((down as u32 * size.0 + across as u32) * 4) as usize;
							if pixels[pixel + 3] > 16 {
								covered += 1;
							}
						}
					}
					let dir = std::env::var("CARGO_TARGET_TMPDIR").unwrap_or_else(|_| {
						format!("{}/../../target/tmp", env!("CARGO_MANIFEST_DIR"))
					});
					std::fs::create_dir_all(&dir).unwrap();
					let path = format!(
						"{dir}/practice_husk_{}_{}_{}.png",
						name,
						nft.collection.name(),
						nft.serial
					);
					let file = std::fs::File::create(&path).unwrap();
					let mut encoder =
						png::Encoder::new(std::io::BufWriter::new(file), size.0, size.1);
					encoder.set_color(png::ColorType::Rgba);
					encoder.set_depth(png::BitDepth::Eight);
					encoder
						.write_header()
						.unwrap()
						.write_image_data(&pixels)
						.unwrap();
					eprintln!("wrote {path}");
					eprintln!(
						"pixel {name} {nft:?}: {covered} husk pixels at ({x:.0}, {y:.0}) of {}x{}",
						size.0, size.1
					);
					assert!(
						covered > 100,
						"{name} {nft:?}: only {covered} pixels of the husk in its own place"
					);
				}
			}
		});
	}

	#[test]
	fn a_still_phone_is_offered_the_hunt_after_ten_seconds_and_is_drawn_for_it() {
		use leptoskit::reactive::traits::GetUntracked;

		let owner = Owner::new();
		owner.with(|| {
			let mut hunt = hunt();
			level(&hunt, Vec3::from_angles(0.0, 0.0), 0.0);
			hunt.begin();
			hunt.tick(0.1);
			// Away from every light, and then still: nothing on the screen
			// changes except the seconds the sigil has been traced.
			level(&hunt, Vec3::from_angles(radians(90.0), 0.0), 1.0);
			hunt.tick(0.1);
			let drawn_before = hunt.drawn.get_untracked();
			let mut real = 0.0;
			loop {
				let Stage::Tracing(trace) = &hunt.stage else {
					panic!("the sigil was caught while the phone was still");
				};
				if trace.seconds() > SKIP_AFTER {
					break;
				}
				hunt.tick(0.1);
				real += 0.125;
				assert!(real < 13.0, "the offer is too late: {real:.1} s");
			}
			assert!(
				hunt.drawn.get_untracked() > drawn_before,
				"a still phone is drawn again when the offer appears"
			);
			assert!(
				real < 13.0,
				"ten seconds of tracing is under thirty real seconds at eight frames a second"
			);
			eprintln!(
				"still phone: the offer appears after {real:.2} real s at eight frames a second"
			);
		});
	}
}
