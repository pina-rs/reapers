//! The camera's permission: the one question a phone is asked before a hunt
//! or a rift follows it, and what the screen does with each answer.
//!
//! The room is read through the camera, so on a phone without `ARCore` (the
//! Saga, the Seeker) a refused permission used to end in a session that had
//! already opened without the picture: the XR task asked the OS inside
//! `start`, dropped the answer, started an orientation session without a
//! camera, and never looked again. A grant made in the phone's settings was
//! missed the same way. This gate asks before any session starts, shows what
//! the OS said, and keeps looking for the grant when the player has gone to
//! the settings, or when a running session opened without the picture.
//!
//! The questions never repeat on their own: the blade's press looks at the
//! OS's state first and puts its prompt only when the grant is not already
//! there; a recheck never prompts, and only the player's own press asks
//! again.
//!
//! A look at the OS's state is not the OS's prompt, and the panel says so.
//! Neither a look nor a prompt that the platform never answers is left
//! standing: the gate gives each its own patience, then abandons the
//! question for the panel that offers the ways on. An answer that arrives
//! after that is stale and starts nothing.
//!
//! Nothing is asked while the game is off the screen, and a grant is acted
//! on only while it is on it. The player grants the camera in the phone's
//! settings with the game behind them: the gate reads that grant when they
//! come back, at once, and only then starts or reconfigures a session that
//! opens the camera.

use std::cell::RefCell;
#[cfg(any(test, all(target_arch = "wasm32", feature = "native")))]
use std::future::Future;
use std::rc::Rc;

#[cfg(any(test, all(target_arch = "wasm32", feature = "native")))]
use futures::FutureExt as _;
use leptoskit::native::Live;
use leptoskit::native::Role;
use leptoskit::prelude::*;

use crate::l10n::Messages;
use crate::platform;
use crate::theme::ASH;
use crate::ui::body;
use crate::ui::label;

/// How long the gate waits between looks at the OS while the player is in
/// the settings, in seconds.
const WAIT_SECONDS: f64 = 1.0;

/// How long the gate watches a running session for a picture it opened
/// without, in seconds.
const WATCH_SECONDS: f64 = 60.0;

/// How far apart those looks are, in seconds.
const WATCH_EVERY: f64 = 4.0;

/// How long the gate waits for the OS to answer a look at its own state, in
/// seconds. A status read comes from the phone's permission table, so it is
/// quick even on a busy host; a look that outlives this is a platform that
/// stopped answering, not a player deciding.
const LOOK_SECONDS: f64 = 5.0;

/// How long the OS's own prompt may stand before the gate offers another
/// way on, in seconds. The player is answering the phone's dialog, so this
/// is long enough to read it and decide, and short enough that a prompt
/// which never appeared is not an endless wall.
const PROMPT_SECONDS: f64 = 40.0;

/// What the platform says about the camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
	/// The OS has allowed it.
	Granted,
	/// Not allowed, and the OS will show its prompt again.
	CanAsk,
	/// Not allowed, and the OS will not ask again: only the settings can
	/// lift it.
	CannotAsk,
	/// The OS cannot distinguish an unasked permission from a refusal.
	Unknown,
	/// A device policy forbids it, which the settings cannot lift.
	Restricted,
	/// This host asks nothing: a browser (`WebXR` asks for its own camera), a
	/// headset drawing its own passthrough, a desktop or a test.
	Unsupported,
}

/// Where the gate stands, as the screen shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
	/// Not asked yet: the briefing stands, and the first press asks.
	#[default]
	Closed,
	/// Nothing stands between the player and the hunt.
	Open,
	/// The OS's state is being read. No prompt is up: only a look at what
	/// the phone already decided.
	Checking,
	/// The OS's own prompt is up.
	Asking,
	/// The platform did not confirm the camera's permission.
	Unavailable,
	/// The camera is off, and it may be asked again.
	Denied,
	/// The camera is off for good: only the phone's settings can lift it.
	Blocked,
	/// The device's own policy forbids it.
	Restricted,
	/// The player has gone to the settings, and the gate watches for the
	/// grant.
	Waiting,
}

/// The question the gate asks the platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
	/// Ask the OS, which may show its prompt.
	Request,
	/// Look at the OS's state without a prompt.
	Status,
	/// Look at the OS's state in the background, without a prompt.
	Poll,
	/// The blade's own press: look at the OS first, and ask only when the
	/// grant is not already there. The screen says it is checking the
	/// camera while it looks.
	Check,
}

impl Question {
	/// How long the gate waits for this question to be answered before it
	/// stops treating it as still in flight.
	const fn patience(self) -> f64 {
		match self {
			Self::Request => PROMPT_SECONDS,
			Self::Status | Self::Poll | Self::Check => LOOK_SECONDS,
		}
	}
}

/// A question accepted by the gate and ready to send to the platform.
#[derive(Clone, Copy)]
pub struct Query {
	pub generation: u64,
	pub question: Question,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
	Stale,
	Settled,
	Request,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Notice {
	StatusUnavailable,
	SettingsFailed,
}

#[derive(Clone, Debug)]
enum WatchDeadline {
	#[cfg(not(all(target_arch = "wasm32", feature = "native")))]
	Simulated(f64),
	#[cfg(any(test, all(target_arch = "wasm32", feature = "native")))]
	Host(Rc<HostWatch>),
}

impl WatchDeadline {
	#[cfg(all(target_arch = "wasm32", feature = "native"))]
	fn start(_seconds: f64) -> Self {
		Self::host(platform::sleep(std::time::Duration::from_secs_f64(
			WATCH_SECONDS,
		)))
	}

	#[cfg(not(all(target_arch = "wasm32", feature = "native")))]
	fn start(seconds: f64) -> Self {
		Self::Simulated(seconds + WATCH_SECONDS)
	}

	#[cfg(any(test, all(target_arch = "wasm32", feature = "native")))]
	fn host(timer: impl Future<Output = bool> + 'static) -> Self {
		let elapsed = Rc::new(std::cell::Cell::new(false));
		let fired = Rc::clone(&elapsed);
		let (task, timer) = async move {
			// A failed timer also closes the watch: the host cannot bound it.
			timer.await;
			fired.set(true);
		}
		.remote_handle();
		platform::spawn(task);
		Self::Host(Rc::new(HostWatch {
			elapsed,
			_timer: timer,
		}))
	}

	fn elapsed(&self, seconds: f64) -> bool {
		match (self, seconds) {
			#[cfg(not(all(target_arch = "wasm32", feature = "native")))]
			(Self::Simulated(until), now) => now >= *until,
			#[cfg(any(test, all(target_arch = "wasm32", feature = "native")))]
			(Self::Host(watch), _) => watch.elapsed.get(),
		}
	}
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "native")))]
#[derive(Debug)]
struct HostWatch {
	elapsed: Rc<std::cell::Cell<bool>>,
	// Dropping the handle cancels a watch when the player leaves.
	_timer: futures::future::RemoteHandle<()>,
}

/// What a hunt or a rift knows about the camera's permission, and what it has
/// asked.
#[derive(Clone, Debug)]
pub struct Gate {
	stage: Stage,
	access: Option<Access>,
	/// Bumped for every question, so an answer to an abandoned one is
	/// dropped rather than moving the gate.
	asked: u64,
	/// The question in flight, if any.
	pending: Option<Question>,
	without: bool,
	/// When the gate last looked.
	checked: f64,
	/// When the pictureless session's permission watch ends.
	watch_until: Option<WatchDeadline>,
	notice: Option<Notice>,
	/// A look owed to the OS as soon as the game is back on screen: it left
	/// while the gate was watching, or a grant arrived while it was away.
	recheck: bool,
}

impl Default for Gate {
	fn default() -> Self {
		Self::new(false)
	}
}

impl Gate {
	/// A gate for a host that asks (`asks`), or one that has nothing to ask.
	pub fn new(asks: bool) -> Self {
		Self {
			stage: if asks { Stage::Closed } else { Stage::Open },
			access: None,
			asked: 0,
			pending: None,
			without: false,
			checked: 0.0,
			watch_until: None,
			notice: None,
			recheck: false,
		}
	}

	pub const fn stage(&self) -> Stage {
		self.stage
	}

	/// Whether the screen should give the manual route to Settings.
	#[cfg(any(not(target_arch = "wasm32"), debug_assertions, test))]
	pub(crate) fn settings_failed(&self) -> bool {
		self.notice == Some(Notice::SettingsFailed)
	}

	/// Whether the player may go on: granted, not needed, or chosen without.
	pub const fn is_open(&self) -> bool {
		matches!(self.stage, Stage::Open)
	}

	/// Whether the gate stands in the hunt's way: a question has been put,
	/// and its answer is not "go on".
	pub const fn blocks(&self) -> bool {
		!matches!(self.stage, Stage::Closed | Stage::Open)
	}

	/// Whether the player chose to hunt with the sensors and a finger alone.
	pub const fn without(&self) -> bool {
		self.without
	}

	#[cfg(test)]
	pub const fn granted(&self) -> bool {
		matches!(self.access, Some(Access::Granted))
	}

	/// The latest question's generation, for a test to answer it.
	#[cfg(test)]
	pub const fn asked(&self) -> u64 {
		self.asked
	}

	/// Asks `question`, answering whether a question was sent and its
	/// generation. A prompt is never asked for while a session is already
	/// open, and never two at once. A look at the OS may replace another
	/// look, or follow a press while one is still in flight: the newest
	/// answer is the one that counts, and the older question's answer is
	/// dropped as stale when it comes.
	pub fn ask(&mut self, question: Question, seconds: f64) -> Option<u64> {
		if self.pending == Some(Question::Request) {
			return None;
		}
		if self.stage == Stage::Open && (question != Question::Poll || self.without) {
			return None;
		}
		self.pending = Some(question);
		self.checked = seconds;
		if question != Question::Poll {
			self.notice = None;
		}
		match question {
			Question::Request => self.stage = Stage::Asking,
			// A look at the OS is not its prompt. Say it is being checked
			// rather than telling the player to allow a prompt that is not
			// on screen.
			Question::Check => self.stage = Stage::Checking,
			Question::Status if matches!(self.stage, Stage::Unavailable | Stage::Blocked) => {
				self.stage = Stage::Checking;
			}
			Question::Status | Question::Poll => {}
		}
		self.asked += 1;
		Some(self.asked)
	}

	/// Accepts only the current answer. Only the initial press can follow
	/// a status reading with a permission request.
	pub fn answer(&mut self, asked: u64, access: Option<Access>) -> Answer {
		if asked != self.asked {
			return Answer::Stale;
		}

		let Some(question) = self.pending.take() else {
			return Answer::Stale;
		};
		let Some(access) = access else {
			self.question_failed(question);
			return Answer::Settled;
		};
		// A grant is not acted on out of sight: it would start a session, or
		// reconfigure one, while the player is still in the settings. It is
		// read again, and acted on, when the game is back on screen.
		if access == Access::Granted && !platform::visible() {
			self.recheck = true;
			return Answer::Stale;
		}
		// Android can report the same unknown after a verified refusal.
		// Keep the Settings path until the OS gives us a definite change.
		let access = match (access, self.access) {
			(Access::Unknown, Some(Access::CannotAsk)) => Access::CannotAsk,
			_ => access,
		};
		self.access = Some(access);
		// A session already running while the gate was open is watched, not
		// stopped: a look that is not the gate's own question never pulls
		// the panel over a live hunt.
		if self.stage != Stage::Open {
			self.stage = match access {
				Access::Granted | Access::Unsupported => Stage::Open,
				Access::CanAsk | Access::Unknown => Stage::Denied,
				Access::CannotAsk if self.stage == Stage::Waiting => Stage::Waiting,
				Access::CannotAsk => Stage::Blocked,
				Access::Restricted => Stage::Restricted,
			};
		}
		if self.stage != Stage::Waiting {
			self.notice = None;
		}
		if question == Question::Check && matches!(access, Access::CanAsk | Access::Unknown) {
			return Answer::Request;
		}
		Answer::Settled
	}

	/// Discards a poll when the pictureless watch ends. Headless views also
	/// expire individual questions on their simulated clock; on native,
	/// the request task delivers that timeout even between frames.
	pub fn expire(&mut self, seconds: f64) -> bool {
		let Some(question) = self.pending else {
			return false;
		};
		let watch_ended =
			question == Question::Poll && self.stage == Stage::Open && self.watch_ended(seconds);
		let question_ended = !asks() && seconds - self.checked >= question.patience();
		if !watch_ended && !question_ended {
			return false;
		}
		self.unask();
		self.question_failed(question);
		true
	}

	/// Offers a fresh status check when a foreground question fails. A
	/// failed look keeps the last confirmed block and its Settings route.
	fn question_failed(&mut self, question: Question) {
		match self.stage {
			Stage::Checking if self.access == Some(Access::CannotAsk) => {
				self.stage = Stage::Blocked;
				self.notice = Some(Notice::StatusUnavailable);
			}
			Stage::Asking | Stage::Checking => self.stage = Stage::Unavailable,
			Stage::Waiting if question == Question::Status => {
				self.notice = Some(Notice::StatusUnavailable);
			}
			_ => {}
		}
	}

	/// Drops the question in flight for good: the hunt or rift is being left,
	/// and no answer to it may start anything.
	pub fn abandon(&mut self) {
		self.unask();
		self.watch_until = None;
		self.recheck = false;
	}

	/// Forgets the question in flight and makes its generation stale.
	fn unask(&mut self) {
		self.pending = None;
		self.asked += 1;
	}

	/// The player chose to hunt without the camera's picture. Any question
	/// still in flight is abandoned.
	pub fn without_camera(&mut self) {
		self.without = true;
		self.stage = Stage::Open;
		self.abandon();
	}

	/// Start watching after a successful Settings launch, or give the
	/// player the manual route if the phone could not open it.
	pub fn settings_result(&mut self, opened: bool, seconds: f64) {
		if !matches!(self.stage, Stage::Blocked | Stage::Waiting) {
			return;
		}

		if opened {
			self.unask();
			self.stage = Stage::Waiting;
			self.checked = seconds;
			self.notice = None;
		} else {
			self.notice = Some(Notice::SettingsFailed);
		}
	}

	/// The question the gate wants asked now, if any. Out of sight it wants
	/// none, and back on screen it looks again at once rather than waiting
	/// out its interval.
	pub fn due(&mut self, seconds: f64, live_without_picture: bool) -> Option<Question> {
		let watching_live = self.stage == Stage::Open
			&& live_without_picture
			&& !self.without
			&& self
				.access
				.is_some_and(|access| access != Access::Unsupported);
		if !(self.stage == Stage::Waiting || watching_live || self.recheck) {
			return None;
		}
		if !platform::visible() {
			self.recheck = true;
			return None;
		}
		if self.pending.is_some() {
			return None;
		}
		let interval = if self.stage == Stage::Waiting {
			WAIT_SECONDS
		} else if watching_live {
			self.watch_until
				.get_or_insert_with(|| WatchDeadline::start(seconds));
			if self.watch_ended(seconds) {
				self.recheck = false;
				return None;
			}
			WATCH_EVERY
		} else {
			0.0
		};
		let owed = std::mem::take(&mut self.recheck);
		(owed || seconds - self.checked >= interval).then_some(Question::Poll)
	}

	fn watch_ended(&self, seconds: f64) -> bool {
		self.watch_until
			.as_ref()
			.is_some_and(|deadline| deadline.elapsed(seconds))
	}
}

/// Pace polls by the host's monotonic frame timestamps where available.
/// Native deadlines use host timers and can elapse between frames.
pub fn clock(view_seconds: f64) -> f64 {
	#[cfg(all(target_arch = "wasm32", feature = "native", not(feature = "web")))]
	{
		crate::render::ticker::native_frame_seconds().unwrap_or(view_seconds)
	}
	#[cfg(not(all(target_arch = "wasm32", feature = "native", not(feature = "web"))))]
	view_seconds
}

/// Whether this host has a camera permission to ask about. A browser's `WebXR`
/// asks for its own camera, and a desktop or a test host has none.
pub const fn asks() -> bool {
	cfg!(all(target_arch = "wasm32", feature = "native"))
}

/// Sends a gate's question once the screen has released its state borrow.
/// The native guest polls on spawn and can complete a failed call inline.
pub fn dispatch<S: 'static>(
	view: &Rc<RefCell<S>>,
	query: Option<Query>,
	answered: fn(&mut S, u64, Option<Access>) -> Option<Query>,
) {
	let Some(query) = query else {
		return;
	};
	let view = Rc::downgrade(view);
	ask(query.question, move |answer| {
		if let Some(view) = view.upgrade() {
			let next = answered(&mut view.borrow_mut(), query.generation, answer);
			dispatch(&view, next, answered);
		}
	});
}

/// Asks the platform `question` and hands its answer to `answered`, on the
/// view's own task. The answer is `None` when the platform could not be
/// asked at all.
fn ask(question: Question, answered: impl FnOnce(Option<Access>) + 'static) {
	#[cfg(test)]
	if let Some((expected, access)) = INLINE_ANSWER.take() {
		assert_eq!(question, expected);
		answered(access);
		return;
	}
	platform::spawn(async move {
		let access = async move {
			match question {
				Question::Request => device::request().await,
				Question::Status | Question::Poll | Question::Check => device::status().await,
			}
		};
		#[cfg(all(target_arch = "wasm32", feature = "native"))]
		let access = before_timeout(
			access,
			platform::sleep(std::time::Duration::from_secs_f64(question.patience())),
		);
		answered(access.await);
	});
}

#[cfg(any(test, all(target_arch = "wasm32", feature = "native")))]
async fn before_timeout(
	access: impl Future<Output = Option<Access>>,
	timer: impl Future<Output = bool>,
) -> Option<Access> {
	let mut access = std::pin::pin!(access.fuse());
	let mut timer = std::pin::pin!(timer.fuse());
	// A timer which elapsed during a stall may be ready alongside the
	// reply. A timer error also leaves the question unconfirmed.
	futures::select_biased! {
		_ = timer => None,
		access = access => access,
	}
}

#[cfg(test)]
thread_local! {
	static INLINE_ANSWER: std::cell::Cell<Option<(Question, Option<Access>)>> =
		const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub fn answer_next_inline(question: Question, access: Option<Access>) {
	INLINE_ANSWER.set(Some((question, access)));
}

/// What the app asks of the device, as one seam: the plugins in a native
/// app, and nothing in a browser or a test.
#[cfg(all(target_arch = "wasm32", feature = "native"))]
mod device {
	use leptoskit_plugin_linking::guest::Linking;
	use leptoskit_plugin_permissions::Permission;
	use leptoskit_plugin_permissions::Status;
	use leptoskit_plugin_permissions::guest::Permissions;
	use leptoskit_xr::Error;
	use leptoskit_xr::Mode;
	use leptoskit_xr::Xr;

	use super::Access;

	/// Whether this device reads the room with its phone camera: an AR
	/// phone, or one that turns by its sensors. A headset draws its own
	/// passthrough over the panel, and a host with no XR at all has no
	/// camera to open, so neither is asked.
	///
	/// The answer cannot change while the app runs, so a phone that has
	/// already given it is not asked again before another permission
	/// question.
	async fn phone() -> Option<bool> {
		thread_local! {
			static KNOWN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
		}
		if let Some(known) = KNOWN.with(std::cell::Cell::get) {
			return Some(known);
		}
		let xr = match Xr::new() {
			Ok(xr) => xr,
			Err(Error::Unavailable) => return Some(false),
			Err(_) => return None,
		};
		let capabilities = xr.capabilities().await.ok()?;
		let phone = capabilities.supports(Mode::PhoneAr)
			|| (capabilities.supports(Mode::Orientation)
				&& !capabilities.supports(Mode::ImmersiveAr));
		// Only a successful look is kept: a host that failed to answer is
		// asked again rather than remembered as no phone at all.
		KNOWN.with(|known| known.set(Some(phone)));
		Some(phone)
	}

	/// Maps an OS authorization onto what the gate can offer.
	fn access(authorization: leptoskit_plugin_permissions::Authorization) -> Access {
		match (authorization.status, authorization.can_prompt) {
			(Status::Granted, _) => Access::Granted,
			(Status::Restricted, _) => Access::Restricted,
			(Status::NotDetermined, _) | (Status::Denied | Status::Unknown, Some(true)) => {
				Access::CanAsk
			}
			(Status::Denied, Some(false)) => Access::CannotAsk,
			(Status::Denied | Status::Unknown, _) => Access::Unknown,
		}
	}

	pub async fn request() -> Option<Access> {
		if !phone().await? {
			return Some(Access::Unsupported);
		}
		let permissions = Permissions::new().ok()?;
		permissions
			.request(Permission::Camera)
			.await
			.ok()
			.map(access)
	}

	pub async fn status() -> Option<Access> {
		if !phone().await? {
			return Some(Access::Unsupported);
		}
		let permissions = Permissions::new().ok()?;
		permissions
			.status(Permission::Camera)
			.await
			.ok()
			.map(access)
	}

	/// Opens this application's page in the phone's settings. Only the
	/// player's own press asks for it.
	pub async fn open_settings() -> bool {
		let Ok(linking) = Linking::new() else {
			return false;
		};
		linking.open_settings().await.is_ok()
	}
}

#[cfg(not(all(target_arch = "wasm32", feature = "native")))]
mod device {
	use super::Access;

	#[allow(clippy::unused_async, reason = "every host shares one signature")]
	pub async fn request() -> Option<Access> {
		Some(Access::Unsupported)
	}

	#[allow(clippy::unused_async, reason = "every host shares one signature")]
	pub async fn status() -> Option<Access> {
		Some(Access::Unsupported)
	}

	#[allow(clippy::unused_async, reason = "every host shares one signature")]
	pub async fn open_settings() -> bool {
		false
	}
}

/// Opens the system settings without holding the view across the bridge call.
pub fn launch_settings<S: 'static>(
	view: &Rc<RefCell<S>>,
	finished: impl FnOnce(&mut S, bool) + 'static,
) {
	let view = Rc::downgrade(view);
	platform::spawn(async move {
		let opened = device::open_settings().await;
		if let Some(view) = view.upgrade() {
			finished(&mut view.borrow_mut(), opened);
		}
	});
}

/// An action the panel's buttons take: the screen's own, so the panel never
/// reaches into a hunt or a rift.
pub type Action = std::sync::Arc<dyn Fn() + Send + Sync>;

/// What the panel's buttons do.
#[derive(Clone)]
pub struct Actions {
	pub allow: Action,
	pub settings: Action,
	pub check: Action,
	pub without: Action,
	pub back: Action,
}

impl Actions {
	/// One action per button, from plain functions.
	pub fn new(
		allow: impl Fn() + Send + Sync + 'static,
		settings: impl Fn() + Send + Sync + 'static,
		check: impl Fn() + Send + Sync + 'static,
		without: impl Fn() + Send + Sync + 'static,
		back: impl Fn() + Send + Sync + 'static,
	) -> Self {
		let action = |run: Box<dyn Fn() + Send + Sync>| -> Action { std::sync::Arc::from(run) };
		Self {
			allow: action(Box::new(allow)),
			settings: action(Box::new(settings)),
			check: action(Box::new(check)),
			without: action(Box::new(without)),
			back: action(Box::new(back)),
		}
	}
}

/// Wires one action to a press.
fn press(action: Action) -> impl Fn() + Send + Sync + 'static {
	move || action()
}

/// The panel that stands between the player and a hunt while the camera is
/// sorted out: opaque vigil page so words keep full contrast over any room,
/// and one clear primary action per permission state. `prefix` names its
/// test ids: `hunt` or `rift`.
pub fn panel(words: &dyn Messages, gate: &Gate, prefix: &str, actions: &Actions) -> Element {
	let stage = gate.stage();
	let (title, text) = match stage {
		Stage::Checking => (words.camera_checking_title(), words.camera_checking_body()),
		Stage::Asking => (words.camera_asking_title(), words.camera_asking_body()),
		Stage::Unavailable => {
			(
				words.camera_unavailable_title(),
				words.camera_unavailable_body(),
			)
		}
		Stage::Denied => (words.camera_denied_title(), words.camera_denied_body()),
		Stage::Blocked => (words.camera_blocked_title(), words.camera_blocked_body()),
		Stage::Restricted => {
			(
				words.camera_restricted_title(),
				words.camera_restricted_body(),
			)
		}
		Stage::Waiting => (words.camera_waiting_title(), words.camera_waiting_body()),
		Stage::Closed | Stage::Open => (words.camera_label(), ""),
	};
	let text = match gate.notice {
		Some(Notice::StatusUnavailable) => words.camera_unavailable_body(),
		Some(Notice::SettingsFailed) => words.camera_settings_failed(),
		None => text,
	};
	View()
		.class(format!(
			"absolute inset-0 {}",
			crate::theme::class::VIGIL_BG
		))
		.child(
			ScrollView().class("flex-1 w-full").child(
				View().class("flex-1 min-h-screen justify-center").child(
					View()
						.class(format!(
							"w-full max-w-[{}px] self-center px-[{}px] pt-safe-offset-6 pb-safe-offset-8 gap-4",
							crate::theme::space::COLUMN_OUTER,
							crate::theme::space::MARGIN
						))
						.role(Role::Dialog)
						.aria_modal(true)
						.accessibility_label(title.to_owned())
						.test_id(format!("{prefix}-camera"))
						.child(label(
							words.camera_label(),
							crate::theme::Step::S2.size(),
							ASH,
						))
						.child(crate::ui::fitted_title(
							title,
							crate::ui::kit::measure(),
							crate::theme::Step::S6,
							crate::theme::PAPER,
						))
						.child(
							body(text, crate::theme::Step::S3.size(), crate::theme::PAPER)
								.test_id(format!("{prefix}-camera-body"))
								.aria_live(Live::Polite),
						)
						.child(
							View()
								.class("w-full pt-2")
								.child(buttons(words, stage, prefix, actions)),
						),
				),
			),
		)
}

/// The panel's buttons, one set for each answer the screen can be showing:
/// at most one Primary, followed by Secondary / Quiet fallbacks.
fn buttons(words: &dyn Messages, stage: Stage, prefix: &str, actions: &Actions) -> Element {
	let spot = crate::ui::light();
	match stage {
		// No prompt is up: a look at the OS's state either answers or the
		// gate offers the ways on, and a device that forbids the camera
		// cannot be asked. Both leave going on without the picture.
		Stage::Checking | Stage::Restricted => without_and_back(words, prefix, actions, true),
		// The OS's dialog is up, or was meant to be. A phone that never puts
		// it up must not leave the player with nothing but leaving: the hunt
		// without the picture is always theirs to choose.
		Stage::Asking => without_and_back(words, prefix, actions, false),
		Stage::Unavailable => {
			View()
				.class("w-full gap-3")
				.child(
					crate::ui::kit::Primary::new(words.camera_check(), spot)
						.test_id(format!("{prefix}-camera-check"))
						.on_press(press(actions.check.clone())),
				)
				.child(without_and_back(words, prefix, actions, false))
		}
		Stage::Denied => {
			View()
				.class("w-full gap-3")
				.child(
					crate::ui::kit::Primary::new(words.camera_allow(), spot)
						.test_id(format!("{prefix}-camera-allow"))
						.on_press(press(actions.allow.clone())),
				)
				.child(without_and_back(words, prefix, actions, false))
		}
		Stage::Blocked | Stage::Waiting => {
			let (
				primary_label,
				secondary_label,
				primary_id,
				secondary_id,
				press_primary,
				press_secondary,
			) = if stage == Stage::Waiting {
				(
					words.camera_check(),
					words.camera_settings(),
					format!("{prefix}-camera-check"),
					format!("{prefix}-camera-settings"),
					actions.check.clone(),
					actions.settings.clone(),
				)
			} else {
				(
					words.camera_settings(),
					words.camera_check(),
					format!("{prefix}-camera-settings"),
					format!("{prefix}-camera-check"),
					actions.settings.clone(),
					actions.check.clone(),
				)
			};
			View()
				.class("w-full gap-3")
				.child(
					crate::ui::kit::Primary::new(primary_label, spot)
						.test_id(primary_id)
						.on_press(press(press_primary)),
				)
				.child(
					crate::ui::kit::Secondary::new(secondary_label)
						.test_id(secondary_id)
						.on_press(press(press_secondary)),
				)
				.child(without_and_back(words, prefix, actions, false))
		}
		// Neither is ever drawn: the panel only stands where a question does.
		Stage::Closed | Stage::Open => View(),
	}
}

/// Going on without the picture, and the way back: the pair every panel that
/// is not the OS's own prompt offers.
fn without_and_back(
	words: &dyn Messages,
	prefix: &str,
	actions: &Actions,
	as_primary: bool,
) -> Element {
	let without = if as_primary {
		crate::ui::kit::Primary::new(words.camera_without(), crate::ui::light())
			.test_id(format!("{prefix}-camera-without"))
			.on_press(press(actions.without.clone()))
	} else {
		crate::ui::kit::Secondary::new(words.camera_without())
			.test_id(format!("{prefix}-camera-without"))
			.on_press(press(actions.without.clone()))
	};
	View()
		.class("w-full gap-2")
		.child(without)
		.child(crate::ui::aside(words.camera_without_detail()))
		.child(
			crate::ui::kit::Quiet::new(words.common_back())
				.test_id(format!("{prefix}-camera-back"))
				.on_press(press(actions.back.clone())),
		)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn asking() -> Gate {
		Gate::new(true)
	}

	#[test]
	fn a_granted_camera_is_checked_without_asking_the_os_again() {
		// The second hunt: the camera was granted by the first, so the
		// blade's press looks at the OS, finds the grant, and never puts the
		// question again.
		let mut gate = asking();
		let checked = gate.ask(Question::Check, 0.0).expect("checked");
		assert_eq!(
			gate.stage(),
			Stage::Checking,
			"a look at the OS is not its prompt"
		);
		assert_eq!(gate.answer(checked, Some(Access::Granted)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Open);
		assert!(gate.granted());
		assert!(
			gate.ask(Question::Request, 1.0).is_none(),
			"a granted camera is not asked for a second time"
		);
	}

	#[test]
	fn only_a_first_look_can_follow_an_unconfirmed_refusal_with_a_prompt() {
		for access in [Access::CanAsk, Access::Unknown] {
			let mut gate = asking();
			let checked = gate.ask(Question::Check, 0.0).expect("checked");
			assert_eq!(gate.answer(checked, Some(access)), Answer::Request);
			assert_eq!(gate.stage(), Stage::Denied);

			let checked = gate.ask(Question::Status, 1.0).expect("checked again");
			assert_eq!(gate.answer(checked, Some(access)), Answer::Settled);
			assert_eq!(gate.stage(), Stage::Denied);
		}
		for access in [Access::CannotAsk, Access::Restricted, Access::Unsupported] {
			let mut gate = asking();
			let checked = gate.ask(Question::Check, 0.0).expect("checked");
			assert_eq!(gate.answer(checked, Some(access)), Answer::Settled);
		}
	}

	#[test]
	fn a_look_the_platform_never_answers_is_given_up_on_and_the_panel_offers_a_way_on() {
		// The second hunt with a granted camera, on a platform whose status
		// read never comes back: the screen must not sit in the look for
		// ever. After the look's patience the gate offers the ways on, and
		// the answer that never came is stale if it arrives later.
		let mut gate = asking();
		let checked = gate.ask(Question::Check, 0.0).expect("checked");
		assert_eq!(gate.stage(), Stage::Checking);

		assert!(!gate.expire(LOOK_SECONDS - 0.1), "the look is still young");
		assert!(gate.expire(LOOK_SECONDS), "the look is given up on");
		assert_eq!(gate.stage(), Stage::Unavailable);
		assert!(gate.pending.is_none(), "nothing is still in flight");
		assert_eq!(
			gate.answer(checked, Some(Access::Granted)),
			Answer::Stale,
			"the answer to the abandoned look is stale"
		);
		assert_eq!(
			gate.stage(),
			Stage::Unavailable,
			"a late grant starts nothing on its own"
		);

		// The player's own press checks again, and this time the OS answers.
		let asked = gate
			.ask(Question::Status, LOOK_SECONDS + 1.0)
			.expect("checked again");
		assert_eq!(gate.stage(), Stage::Checking);
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Open);
	}

	#[test]
	fn a_press_replaces_a_look_still_in_flight_and_the_older_answer_is_stale() {
		// A press must never be swallowed by a look the platform is slow to
		// answer: the newest question is the one that counts.
		let mut gate = asking();
		let first = gate.ask(Question::Check, 0.0).expect("first check");
		let second = gate.ask(Question::Check, 0.2).expect("second check");
		assert!(second > first);
		assert_eq!(
			gate.answer(first, Some(Access::Granted)),
			Answer::Stale,
			"the replaced look's answer is stale"
		);
		assert!(!gate.is_open());
		assert_eq!(gate.answer(second, Some(Access::Granted)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Open);
	}

	#[test]
	fn a_prompt_that_is_never_answered_offers_another_way_on() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		assert_eq!(gate.stage(), Stage::Asking);

		assert!(
			!gate.expire(PROMPT_SECONDS - 0.1),
			"a player may take a while to read the OS's prompt"
		);
		assert!(gate.expire(PROMPT_SECONDS));
		assert_eq!(gate.stage(), Stage::Unavailable);
		assert!(!gate.is_open());
		assert_eq!(
			gate.answer(asked, Some(Access::Granted)),
			Answer::Stale,
			"the prompt's answer arrives for an abandoned question"
		);
		assert_eq!(gate.stage(), Stage::Unavailable);
	}

	#[test]
	fn a_second_prompt_is_not_asked_while_the_first_stands() {
		let mut gate = asking();
		gate.ask(Question::Request, 0.0).expect("asked");
		assert!(gate.ask(Question::Request, 1.0).is_none());
		assert!(
			gate.ask(Question::Status, 1.0).is_none(),
			"a background look does not run behind the OS's own prompt"
		);
		assert!(gate.due(5.0, true).is_none());
	}

	#[test]
	fn a_background_look_does_not_raise_the_panel() {
		let mut gate = asking();
		let asked = gate.ask(Question::Poll, 0.0).expect("asked");
		assert_eq!(gate.stage(), Stage::Closed);
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Open);
	}

	#[test]
	fn a_granted_camera_opens_the_gate_at_once() {
		let mut gate = asking();
		assert_eq!(gate.stage(), Stage::Closed);
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		assert_eq!(gate.stage(), Stage::Asking);

		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Open);
		assert!(gate.granted());
	}

	#[test]
	fn a_refusal_that_can_be_asked_again_offers_the_question() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::CanAsk));

		assert_eq!(gate.stage(), Stage::Denied);
		assert!(!gate.is_open());
	}

	#[test]
	fn a_refusal_that_cannot_be_asked_again_waits_on_the_settings() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::CannotAsk));
		assert_eq!(gate.stage(), Stage::Blocked);

		let checked = gate.ask(Question::Status, 1.0).expect("checked again");
		assert_eq!(gate.answer(checked, Some(Access::Unknown)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Blocked);

		gate.settings_result(true, 2.0);
		assert_eq!(gate.stage(), Stage::Waiting);

		// Still off: the gate waits rather than pretending it was asked.
		let asked = gate.ask(Question::Poll, 3.0).expect("asked");
		gate.answer(asked, Some(Access::Unknown));
		assert_eq!(gate.stage(), Stage::Waiting);

		// Granted in the settings: the hunt may begin.
		let asked = gate.ask(Question::Status, 4.0).expect("asked");
		gate.answer(asked, Some(Access::Granted));
		assert_eq!(gate.stage(), Stage::Open);
	}

	#[test]
	fn a_restriction_is_not_something_the_settings_can_lift() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::Restricted));

		assert_eq!(gate.stage(), Stage::Restricted);
		assert!(!gate.is_open());
	}

	#[test]
	fn a_host_with_nothing_to_ask_opens_at_once() {
		let mut gate = Gate::new(false);
		assert_eq!(gate.stage(), Stage::Open);
		assert!(gate.ask(Question::Request, 0.0).is_none());

		// A platform that cannot be asked is not a refusal either.
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::Unsupported));
		assert_eq!(gate.stage(), Stage::Open);
	}

	#[test]
	fn an_answer_to_an_abandoned_question_does_not_move_the_gate() {
		let mut gate = asking();
		let first = gate.ask(Question::Request, 0.0).expect("asked");
		gate.without_camera();
		assert_eq!(gate.stage(), Stage::Open);
		assert_eq!(gate.answer(first, Some(Access::CannotAsk)), Answer::Stale);
		assert_eq!(gate.stage(), Stage::Open);
		assert!(gate.without());
	}

	#[test]
	fn a_prompt_that_could_not_be_put_up_offers_a_status_check() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		assert_eq!(gate.answer(asked, None), Answer::Settled);

		assert_eq!(gate.stage(), Stage::Unavailable);
		assert!(gate.pending.is_none());
		let again = gate.ask(Question::Status, 1.0).expect("checked again");
		assert!(again > asked);
		assert_eq!(gate.answer(again, Some(Access::Unknown)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Denied);
		let retry = gate.ask(Question::Request, 2.0).expect("asked again");
		assert_eq!(gate.answer(retry, Some(Access::Granted)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Open);
	}

	#[test]
	fn a_bridge_failure_leaves_permission_unconfirmed() {
		let mut gate = asking();
		let checked = gate.ask(Question::Check, 0.0).expect("checked");
		assert_eq!(gate.answer(checked, None), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Unavailable);
		assert!(gate.pending.is_none());
	}

	#[test]
	fn a_failed_recheck_keeps_the_settings_route_after_a_verified_block() {
		for times_out in [false, true] {
			let mut gate = asking();
			let asked = gate.ask(Question::Request, 0.0).expect("asked");
			assert_eq!(gate.answer(asked, Some(Access::CannotAsk)), Answer::Settled);

			let checked = gate.ask(Question::Status, 1.0).expect("recheck");
			assert_eq!(gate.stage(), Stage::Checking);
			if times_out {
				assert!(gate.expire(6.0));
				assert_eq!(gate.answer(checked, Some(Access::Granted)), Answer::Stale);
			} else {
				assert_eq!(gate.answer(checked, None), Answer::Settled);
			}
			assert_eq!(gate.stage(), Stage::Blocked);
			assert_eq!(gate.notice, Some(Notice::StatusUnavailable));

			let retry = gate.ask(Question::Status, 7.0).expect("recheck again");
			assert_eq!(gate.answer(retry, Some(Access::Granted)), Answer::Settled);
			assert!(gate.is_open());
			assert_eq!(gate.notice, None);
		}
	}

	#[test]
	fn a_host_timeout_wins_when_the_guest_resumes_with_a_late_reply() {
		use std::future::pending;
		use std::future::ready;

		use futures::executor::block_on;

		let granted = Some(Access::Granted);
		assert_eq!(block_on(before_timeout(ready(granted), pending())), granted);
		assert_eq!(block_on(before_timeout(pending(), ready(true))), None);
		assert_eq!(block_on(before_timeout(pending(), ready(false))), None);

		block_on(async {
			let (reply, access) = futures::channel::oneshot::channel();
			let (wake, timer) = futures::channel::oneshot::channel::<()>();
			let mut answer = std::pin::pin!(before_timeout(
				async { access.await.expect("the host replies") },
				async { timer.await.is_ok() },
			));
			assert!(futures::poll!(&mut answer).is_pending());

			// Both results are ready when the stalled guest runs again.
			reply.send(granted).expect("reply pending");
			wake.send(()).expect("timer pending");
			assert_eq!(answer.await, None);
		});
	}

	#[test]
	fn a_host_watch_ends_even_when_no_frames_advance() {
		let mut gate = asking();
		let asked = gate.ask(Question::Check, 0.0).expect("asked");
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);

		let (wake, timer) = futures::channel::oneshot::channel::<()>();
		gate.watch_until = Some(WatchDeadline::host(async { timer.await.is_ok() }));
		platform::run_until_stalled();

		let query = gate.due(4.0, true).expect("first poll");
		let poll = gate.ask(query, 4.0).expect("asked");
		assert!(!gate.expire(4.0));

		wake.send(()).expect("watch is still waiting on the host");
		platform::run_until_stalled();

		assert!(
			gate.expire(4.0),
			"the same frame time still sees the cutoff"
		);
		assert_eq!(gate.answer(poll, Some(Access::Granted)), Answer::Stale);
		assert_eq!(gate.due(4.0, true), None);
		assert!(gate.is_open());
	}

	#[test]
	fn settings_poll_failures_are_quiet_and_manual_check_failures_are_visible() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::CannotAsk));
		gate.settings_result(true, 10.0);

		assert_eq!(gate.due(10.5, false), None);
		let poll = gate.due(11.0, false).expect("first settings poll");
		assert_eq!(poll, Question::Poll);
		let asked = gate.ask(poll, 11.0).expect("asked");
		assert_eq!(gate.due(12.0, false), None, "one question at a time");
		assert_eq!(gate.answer(asked, None), Answer::Settled);
		assert_eq!(gate.notice, None);

		let manual = gate.ask(Question::Status, 12.0).expect("manual check");
		assert_eq!(gate.answer(manual, None), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Waiting);
		assert_eq!(gate.notice, Some(Notice::StatusUnavailable));

		let poll = gate.due(13.0, false).expect("settings watch continues");
		let asked = gate.ask(poll, 13.0).expect("asked");
		let manual = gate.ask(Question::Status, 14.0).expect("manual check");
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Stale);
		assert!(gate.expire(14.0 + LOOK_SECONDS));
		assert_eq!(gate.stage(), Stage::Waiting);
		assert_eq!(gate.notice, Some(Notice::StatusUnavailable));
		assert_eq!(gate.answer(manual, Some(Access::Granted)), Answer::Stale);

		let poll = gate.due(20.0, false).expect("settings watch continues");
		let asked = gate.ask(poll, 20.0).expect("asked");
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
		assert!(gate.is_open());
		assert_eq!(gate.notice, None);
	}

	#[test]
	fn the_pictureless_watch_polls_for_sixty_seconds_even_with_stalls() {
		for cadence in [4, 5] {
			let mut gate = asking();
			let asked = gate.ask(Question::Check, 0.0).expect("asked");
			assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
			let mut polls = Vec::new();
			let mut stalled = None;

			for second in 0..=65 {
				let at = f64::from(second);
				if gate.expire(at) {
					let asked = stalled.take().expect("a pending poll expired");
					assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Stale);
				}
				if let Some(question) = gate.due(at, true) {
					assert_eq!(question, Question::Poll);
					polls.push(second);
					let asked = gate.ask(question, at).expect("asked");
					if cadence == 4 {
						assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
					} else {
						assert!(stalled.replace(asked).is_none());
					}
				}
			}
			assert_eq!(polls, (4..60).step_by(cadence).collect::<Vec<_>>());
			assert!(
				stalled.is_none(),
				"the deadline expires the last stalled poll"
			);
		}
	}

	/// A gate whose player has gone to the settings from a refusal the OS
	/// will not repeat, as `Open Settings` leaves it.
	fn in_settings(at: f64) -> Gate {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::CannotAsk));
		gate.settings_result(true, at);
		assert_eq!(gate.stage(), Stage::Waiting);
		gate
	}

	#[test]
	fn nothing_is_asked_while_the_game_is_off_the_screen() {
		let mut gate = in_settings(10.0);
		platform::set_visible(false);
		for second in 11..40 {
			assert_eq!(
				gate.due(f64::from(second), false),
				None,
				"the settings are in front: the OS is not asked"
			);
		}

		// Back on screen, the gate looks at once, not a second later.
		platform::set_visible(true);
		assert_eq!(gate.due(40.0, false), Some(Question::Poll));
		let asked = gate.ask(Question::Poll, 40.0).expect("asked");
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
		assert!(gate.is_open());
	}

	#[test]
	fn a_grant_that_arrives_off_the_screen_opens_nothing_until_the_game_is_back() {
		// A look sent while the game was in front is answered after the
		// player went to the settings and allowed the camera there.
		let mut gate = in_settings(10.0);
		let poll = gate.due(11.0, false).expect("settings poll");
		let asked = gate.ask(poll, 11.0).expect("asked");
		platform::set_visible(false);
		assert_eq!(
			gate.answer(asked, Some(Access::Granted)),
			Answer::Stale,
			"a grant out of sight starts nothing"
		);
		assert_eq!(gate.stage(), Stage::Waiting);
		assert!(!gate.is_open());
		assert_eq!(gate.due(11.2, false), None);

		// The game comes back: the grant is read again at once and applied.
		platform::set_visible(true);
		let poll = gate.due(11.2, false).expect("a look owed on return");
		let asked = gate.ask(poll, 11.2).expect("asked");
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
		assert!(gate.is_open());
		assert_eq!(gate.due(20.0, false), None, "nothing more is owed");
	}

	#[test]
	fn a_pressed_check_answered_off_the_screen_is_looked_at_again_on_return() {
		let mut gate = asking();
		let checked = gate.ask(Question::Check, 0.0).expect("checked");
		platform::set_visible(false);
		assert_eq!(gate.answer(checked, Some(Access::Granted)), Answer::Stale);
		assert_eq!(gate.stage(), Stage::Checking);
		assert_eq!(gate.due(1.0, false), None);

		platform::set_visible(true);
		let poll = gate.due(1.0, false).expect("a look owed on return");
		let asked = gate.ask(poll, 1.0).expect("asked");
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
		assert!(gate.is_open());
	}

	#[test]
	fn a_running_session_without_its_picture_is_not_watched_off_the_screen() {
		let mut gate = asking();
		let asked = gate.ask(Question::Check, 0.0).expect("asked");
		assert_eq!(gate.answer(asked, Some(Access::Granted)), Answer::Settled);
		assert_eq!(gate.due(4.0, true), Some(Question::Poll));
		let asked = gate.ask(Question::Poll, 4.0).expect("asked");
		platform::set_visible(false);
		assert_eq!(
			gate.answer(asked, Some(Access::Granted)),
			Answer::Stale,
			"the running session is not handed the camera out of sight"
		);
		assert_eq!(gate.due(8.0, true), None);
		assert_eq!(gate.due(12.0, true), None);

		platform::set_visible(true);
		assert_eq!(gate.due(12.5, true), Some(Question::Poll));
	}

	#[test]
	fn refusals_and_an_opt_out_off_the_screen_behave_as_before() {
		// Only a grant waits for the screen: a refusal changes nothing that
		// opens the camera, and is shown as it always was.
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		platform::set_visible(false);
		assert_eq!(gate.answer(asked, Some(Access::CannotAsk)), Answer::Settled);
		assert_eq!(gate.stage(), Stage::Blocked);
		platform::set_visible(true);
		assert_eq!(gate.due(5.0, false), None, "a refusal owes no look");

		// Choosing to hunt without the camera drops a look owed on return.
		let mut gate = asking();
		let checked = gate.ask(Question::Check, 0.0).expect("checked");
		platform::set_visible(false);
		assert_eq!(gate.answer(checked, Some(Access::Granted)), Answer::Stale);
		platform::set_visible(true);
		gate.without_camera();
		assert_eq!(gate.due(1.0, true), None);
	}

	#[test]
	fn a_deliberate_opt_out_disables_the_pictureless_watch() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::CannotAsk));
		gate.without_camera();
		assert_eq!(gate.due(4.0, true), None);
		assert!(gate.ask(Question::Poll, 4.0).is_none());
	}

	#[test]
	fn a_blocked_panel_offers_the_settings_the_check_and_a_hunt_without_the_camera() {
		use std::sync::Arc;
		use std::sync::Mutex;

		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let pressed = Arc::new(Mutex::new(""));
		let mark = |name: &'static str| {
			let pressed = Arc::clone(&pressed);
			move || *pressed.lock().expect("the pressed mark") = name
		};
		let actions = Actions::new(
			mark("allow"),
			mark("settings"),
			mark("check"),
			mark("without"),
			mark("back"),
		);
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::CannotAsk));
		let mut waiting_gate = gate.clone();
		waiting_gate.settings_result(true, 1.0);
		let checked = waiting_gate.ask(Question::Status, 2.0).expect("checked");
		waiting_gate.answer(checked, None);
		gate.settings_result(false, 1.0);
		assert_eq!(gate.stage(), Stage::Blocked);
		assert_eq!(gate.due(2.0, false), None);
		let owner = leptoskit::reactive::owner::Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					View().class("relative w-full h-screen").child(super::panel(
						&crate::l10n::En,
						&gate,
						"hunt",
						&actions,
					))
				})
			},
			390.0,
			844.0,
		)
		.expect("the panel mounts");

		for id in [
			"hunt-camera",
			"hunt-camera-settings",
			"hunt-camera-check",
			"hunt-camera-without",
			"hunt-camera-back",
		] {
			assert!(tester.find(&Finder::test_id(id)).is_ok(), "{id}");
		}
		assert!(tester.find(&Finder::test_id("hunt-camera-allow")).is_err());
		assert!(
			tester
				.find(&Finder::text(crate::l10n::En.camera_settings_failed()))
				.is_ok()
		);
		tester
			.tap(&Finder::test_id("hunt-camera-settings"))
			.expect("the settings button presses");
		assert_eq!(*pressed.lock().unwrap(), "settings");

		// The waiting panel is the same panel with the check first: the gate
		// is looking on its own clock, and the button is the player's.
		let waiting = Actions::new(
			mark("allow"),
			mark("settings"),
			mark("check"),
			mark("without"),
			mark("back"),
		);
		let waiting_owner = leptoskit::reactive::owner::Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				waiting_owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					View().class("relative w-full h-screen").child(super::panel(
						&crate::l10n::En,
						&waiting_gate,
						"rift",
						&waiting,
					))
				})
			},
			390.0,
			844.0,
		)
		.expect("the waiting panel mounts");
		assert!(
			tester
				.find(&Finder::text(crate::l10n::En.camera_unavailable_body()))
				.is_ok()
		);
		tester
			.tap(&Finder::test_id("rift-camera-check"))
			.expect("the check button presses");
		assert_eq!(*pressed.lock().unwrap(), "check");
	}

	#[test]
	fn an_asking_panel_leaves_a_way_on_without_the_picture() {
		// A prompt the phone never put up must not leave the player with
		// nothing but leaving the hunt.
		use std::sync::Arc;
		use std::sync::Mutex;

		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let pressed = Arc::new(Mutex::new(""));
		let mark = |name: &'static str| {
			let pressed = Arc::clone(&pressed);
			move || *pressed.lock().expect("the pressed mark") = name
		};
		let actions = Actions::new(
			mark("allow"),
			mark("settings"),
			mark("check"),
			mark("without"),
			mark("back"),
		);
		let owner = leptoskit::reactive::owner::Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					View().class("relative w-full h-screen").child(super::panel(
						&crate::l10n::En,
						&Gate {
							stage: Stage::Asking,
							..asking()
						},
						"hunt",
						&actions,
					))
				})
			},
			390.0,
			844.0,
		)
		.expect("the asking panel mounts");

		for id in ["hunt-camera-without", "hunt-camera-back"] {
			assert!(tester.find(&Finder::test_id(id)).is_ok(), "{id}");
		}
		tester
			.tap(&Finder::test_id("hunt-camera-without"))
			.expect("going on without the picture presses");
		assert_eq!(*pressed.lock().unwrap(), "without");
	}

	#[test]
	fn a_panel_for_a_look_never_claims_a_prompt_is_up() {
		// The second hunt: the phone is reading the grant it already gave.
		// Nothing is on screen to allow, so the panel must not tell the
		// player to allow a prompt, and must offer the way on without the
		// picture instead.
		use std::sync::Arc;
		use std::sync::Mutex;

		use leptoskit_testing::Finder;
		use leptoskit_testing::WidgetTester;

		let pressed = Arc::new(Mutex::new(""));
		let mark = |name: &'static str| {
			let pressed = Arc::clone(&pressed);
			move || *pressed.lock().expect("the pressed mark") = name
		};
		let actions = Actions::new(
			mark("allow"),
			mark("settings"),
			mark("check"),
			mark("without"),
			mark("back"),
		);
		let owner = leptoskit::reactive::owner::Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					View().class("relative w-full h-screen").child(super::panel(
						&crate::l10n::En,
						&Gate {
							stage: Stage::Checking,
							..asking()
						},
						"hunt",
						&actions,
					))
				})
			},
			390.0,
			844.0,
		)
		.expect("the checking panel mounts");

		assert!(tester.find(&Finder::text("Checking the camera")).is_ok());
		assert!(
			tester
				.find(&Finder::text(
					"Allow the camera in the prompt. Reapers reads your room through it, and the husk hides in what you see."
				))
				.is_err(),
			"a look at the OS is not its prompt"
		);
		for id in ["hunt-camera-without", "hunt-camera-back"] {
			assert!(tester.find(&Finder::test_id(id)).is_ok(), "{id}");
		}
		for id in [
			"hunt-camera-allow",
			"hunt-camera-settings",
			"hunt-camera-check",
		] {
			assert!(
				tester.find(&Finder::test_id(id)).is_err(),
				"{id} has no meaning while the OS's state is being read"
			);
		}
		tester
			.tap(&Finder::test_id("hunt-camera-without"))
			.expect("going on without the picture presses");
		assert_eq!(*pressed.lock().unwrap(), "without");
	}
}
