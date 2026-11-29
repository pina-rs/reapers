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

use leptoskit::native::Live;
use leptoskit::native::Role;
use leptoskit::prelude::*;

use crate::l10n::Messages;
use crate::platform;
use crate::theme::ASH;
use crate::theme::BONE;
use crate::theme::CONTENT_WIDTH;
use crate::ui::LedgerButton;
use crate::ui::body;
use crate::ui::display;
use crate::ui::gap;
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
	/// The blade's own press: look at the OS first, and ask only when the
	/// grant is not already there. The screen says it is checking the
	/// camera while it looks.
	Check,
}

impl Question {
	/// The question's name, for the developer's transition ring.
	pub const fn name(self) -> &'static str {
		match self {
			Self::Request => "request",
			Self::Status => "status",
			Self::Check => "check",
		}
	}

	/// How long the gate waits for this question to be answered before it
	/// stops treating it as still in flight.
	const fn patience(self) -> f64 {
		match self {
			Self::Request => PROMPT_SECONDS,
			Self::Status | Self::Check => LOOK_SECONDS,
		}
	}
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
	/// Seconds on the view's clock when the gate last looked.
	checked: f64,
	/// Seconds the gate has spent watching a running session for the picture.
	watching: f64,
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
			watching: 0.0,
		}
	}

	pub const fn stage(&self) -> Stage {
		self.stage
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

	pub const fn access(&self) -> Option<Access> {
		self.access
	}

	pub const fn granted(&self) -> bool {
		matches!(self.access, Some(Access::Granted))
	}

	/// The question in flight, for a test to answer it.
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
		if self.stage == Stage::Open && question != Question::Status {
			return None;
		}
		self.pending = Some(question);
		self.checked = seconds;
		match question {
			Question::Request => self.stage = Stage::Asking,
			// A look at the OS is not its prompt. Say it is being checked
			// rather than telling the player to allow a prompt that is not
			// on screen.
			Question::Check if self.stage == Stage::Closed => self.stage = Stage::Checking,
			Question::Check | Question::Status => {}
		}
		self.asked += 1;
		Some(self.asked)
	}

	/// Takes the platform's answer to `asked`, answering whether it was the
	/// newest question. `None` is the platform failing to answer at all:
	/// the gate keeps its place and looks again.
	pub fn answer(&mut self, asked: u64, access: Option<Access>) -> bool {
		if asked != self.asked || self.pending.is_none() {
			return false;
		}
		self.pending = None;
		let Some(access) = access else {
			if matches!(self.stage, Stage::Asking | Stage::Checking) {
				// A prompt that could not be put up, or a look that failed
				// outright, is not a refusal: the panel offers the question
				// again.
				self.stage = Stage::Denied;
			}
			return true;
		};
		self.access = Some(access);
		// A session already running while the gate was open is watched, not
		// stopped: a look that is not the gate's own question never pulls
		// the panel over a live hunt.
		if self.stage != Stage::Open {
			self.stage = match access {
				Access::Granted | Access::Unsupported => Stage::Open,
				Access::CanAsk => Stage::Denied,
				Access::CannotAsk if self.stage == Stage::Waiting => Stage::Waiting,
				Access::CannotAsk => Stage::Blocked,
				Access::Restricted => Stage::Restricted,
			};
		}
		true
	}

	/// Abandons a question the platform has not answered within its
	/// patience, so a stalled platform never holds the screen in a question
	/// of its own. Answers whether one was abandoned: its answer, if it ever
	/// comes, is stale. A prompt or a look that was still standing falls back
	/// to the panel that offers the ways on; a background look just lets the
	/// gate hear questions again.
	pub fn expire(&mut self, seconds: f64) -> bool {
		let Some(question) = self.pending else {
			return false;
		};
		if seconds - self.checked < question.patience() {
			return false;
		}
		self.unask();
		if matches!(self.stage, Stage::Asking | Stage::Checking) {
			self.stage = Stage::Denied;
		}
		true
	}

	/// Drops the question in flight for good: the hunt or rift is being left,
	/// and no answer to it may start anything.
	pub fn abandon(&mut self) {
		self.unask();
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
		self.unask();
	}

	/// The player went to the phone's settings: watch for the grant.
	pub fn settings_opened(&mut self, seconds: f64) {
		self.stage = Stage::Waiting;
		self.checked = seconds;
		self.watching = 0.0;
	}

	/// The question the gate wants asked now, if any.
	pub fn due(
		&mut self,
		delta: f64,
		seconds: f64,
		live_without_picture: bool,
	) -> Option<Question> {
		if self.pending.is_some() {
			return None;
		}
		if self.stage == Stage::Waiting {
			if seconds - self.checked < WAIT_SECONDS {
				return None;
			}
			self.checked = seconds;
			return Some(Question::Status);
		}
		// A session that opened without the picture gets a while to recover
		// it: a grant made elsewhere, or a camera that was briefly busy.
		let watching = live_without_picture
			&& !self.without
			&& matches!(
				self.access,
				Some(Access::Granted | Access::CanAsk | Access::CannotAsk | Access::Restricted)
			);
		if !watching {
			return None;
		}
		self.watching += delta;
		if self.watching > WATCH_SECONDS || seconds - self.checked < WATCH_EVERY {
			return None;
		}
		self.checked = seconds;
		Some(Question::Status)
	}
}

/// Whether the first look at the OS leaves the question to be asked: a grant
/// needs no prompt, an unsupported host has none to put up, and a restriction
/// cannot be lifted by one. Everything else — including Android's `Unknown`,
/// which its status APIs answer for a permission that was never requested as
/// well as for one refused for good — must be put to the OS, because only its
/// answer says which it is.
pub const fn must_ask(access: Option<Access>) -> bool {
	!matches!(
		access,
		Some(Access::Granted | Access::Unsupported | Access::Restricted)
	)
}

/// Whether this host has a camera permission to ask about. A browser's `WebXR`
/// asks for its own camera, and a desktop or a test host has none.
pub const fn asks() -> bool {
	cfg!(all(target_arch = "wasm32", feature = "native"))
}

/// Asks the platform `question` and hands its answer to `answered`, on the
/// view's own task. The answer is `None` when the platform could not be
/// asked at all.
pub fn ask(question: Question, answered: impl FnOnce(Option<Access>) + 'static) {
	crate::dev::camera_diag::record(format!("{} task started", question.name()));
	platform::spawn(async move {
		let access = match question {
			Question::Request => request().await,
			Question::Status | Question::Check => status().await,
		};
		crate::dev::camera_diag::record(format!(
			"{} task answered {}",
			question.name(),
			describe(access)
		));
		answered(access);
	});
}

/// An answer or a failure, for the developer's transition ring.
pub(crate) fn describe(access: Option<Access>) -> &'static str {
	match access {
		Some(Access::Granted) => "granted",
		Some(Access::CanAsk) => "can ask",
		Some(Access::CannotAsk) => "cannot ask",
		Some(Access::Restricted) => "restricted",
		Some(Access::Unsupported) => "unsupported",
		None => "no answer",
	}
}

/// What the app asks of the device, as one seam: the plugins in a native
/// app, and nothing in a browser or a test.
#[cfg(all(target_arch = "wasm32", feature = "native"))]
mod device {
	use leptoskit_plugin_linking::guest::Linking;
	use leptoskit_plugin_permissions::Permission;
	use leptoskit_plugin_permissions::Status;
	use leptoskit_plugin_permissions::guest::Permissions;
	use leptoskit_xr::Mode;
	use leptoskit_xr::Xr;

	use super::Access;
	use super::describe;

	/// Whether this device reads the room with its phone camera: an AR
	/// phone, or one that turns by its sensors. A headset draws its own
	/// passthrough over the panel, and a host with no XR at all has no
	/// camera to open, so neither is asked.
	///
	/// The answer cannot change while the app runs, so a phone that has
	/// already given it is not asked again before another permission
	/// question.
	async fn phone() -> bool {
		thread_local! {
			static KNOWN: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
		}
		if let Some(known) = KNOWN.with(std::cell::Cell::get) {
			crate::dev::camera_diag::record("phone known");
			return known;
		}
		let Ok(xr) = Xr::new() else {
			return false;
		};
		crate::dev::camera_diag::record("capabilities begin");
		let Ok(capabilities) = xr.capabilities().await else {
			crate::dev::camera_diag::record("capabilities failed");
			return false;
		};
		let phone = capabilities.supports(Mode::PhoneAr)
			|| (capabilities.supports(Mode::Orientation)
				&& !capabilities.supports(Mode::ImmersiveAr));
		crate::dev::camera_diag::record(format!(
			"capabilities ok: phone {phone}, ar {}, turning {}, headset {}",
			capabilities.supports(Mode::PhoneAr),
			capabilities.supports(Mode::Orientation),
			capabilities.supports(Mode::ImmersiveAr)
		));
		// Only a successful look is kept: a host that failed to answer is
		// asked again rather than remembered as no phone at all.
		KNOWN.with(|known| known.set(Some(phone)));
		phone
	}

	/// Maps an OS authorization onto what the gate can offer.
	fn access(authorization: leptoskit_plugin_permissions::Authorization) -> Access {
		match authorization.status {
			Status::Granted => Access::Granted,
			Status::Restricted => Access::Restricted,
			// Not asked yet: the OS can still put its prompt up.
			Status::NotDetermined => Access::CanAsk,
			// Android's status APIs cannot tell a never-requested permission
			// from a permanently refused one, so `Unknown` answers with the
			// same can-prompt flag a denial does: only a prompt coming back
			// says which it is.
			Status::Denied | Status::Unknown => {
				if authorization.can_prompt == Some(true) {
					Access::CanAsk
				} else {
					Access::CannotAsk
				}
			}
		}
	}

	pub async fn request() -> Option<Access> {
		crate::dev::camera_diag::record("request begin");
		if !phone().await {
			crate::dev::camera_diag::record("request: not a phone");
			return Some(Access::Unsupported);
		}
		let Ok(permissions) = Permissions::new() else {
			return Some(Access::Unsupported);
		};
		crate::dev::camera_diag::record("plugin request begin");
		if let Ok(authorization) = permissions.request(Permission::Camera).await {
			let access = access(authorization);
			crate::dev::camera_diag::record(format!("plugin request {}", describe(Some(access))));
			Some(access)
		} else {
			// The host has no camera to ask about, or the question could not
			// be put up: the gate keeps its place rather than assuming a
			// grant or a refusal.
			crate::dev::camera_diag::record("plugin request failed");
			None
		}
	}

	pub async fn status() -> Option<Access> {
		let Ok(permissions) = Permissions::new() else {
			return Some(Access::Unsupported);
		};
		crate::dev::camera_diag::record("plugin status begin");
		if let Ok(authorization) = permissions.status(Permission::Camera).await {
			let access = access(authorization);
			crate::dev::camera_diag::record(format!("plugin status {}", describe(Some(access))));
			Some(access)
		} else {
			crate::dev::camera_diag::record("plugin status failed");
			None
		}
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

pub async fn request() -> Option<Access> {
	device::request().await
}

pub async fn status() -> Option<Access> {
	device::status().await
}

pub async fn open_settings() -> bool {
	device::open_settings().await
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
/// sorted out. `prefix` names its test ids: `hunt` or `rift`.
pub fn panel(words: &dyn Messages, stage: Stage, prefix: &str, actions: &Actions) -> Element {
	let (title, text) = match stage {
		Stage::Checking => (words.camera_checking_title(), words.camera_checking_body()),
		Stage::Asking => (words.camera_asking_title(), words.camera_asking_body()),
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
	let mut column = View()
		.role(Role::Dialog)
		.aria_modal(true)
		.test_id(format!("{prefix}-camera"))
		.child(label(words.camera_label(), 11, ASH))
		.child(gap(10))
		.child(display(title, 34, BONE))
		.child(gap(14))
		.child(
			body(text, 15, BONE)
				.test_id(format!("{prefix}-camera-body"))
				.aria_live(Live::Polite),
		)
		.child(gap(26))
		.child(buttons(words, stage, prefix, actions));
	// The developer's transition ring, while a physical run is being read.
	// A player never sees it: it is empty, and nothing records, in a release.
	let diag = crate::dev::camera_diag::line();
	if !diag.is_empty() {
		column = column.child(gap(18)).child(
			body(diag, 10, ASH)
				.class("font-[var(--figures)]")
				.test_id(format!("{prefix}-camera-diag")),
		);
	}
	View()
		.class("absolute inset-0 pt-safe pb-safe bg-[#16121ad1]")
		.child(
			ScrollView().class("flex-1 w-full").child(
				View().class("flex-1 justify-center").child(
					View()
						.class(format!(
							"w-full {CONTENT_WIDTH} self-center px-7 pt-safe-offset-6 pb-safe-offset-7"
						))
						.child(column),
				),
			),
		)
}

/// The panel's buttons, one set for each answer the screen can be showing.
fn buttons(words: &dyn Messages, stage: Stage, prefix: &str, actions: &Actions) -> Element {
	match stage {
		// No prompt is up: a look at the OS's state either answers or the
		// gate offers the ways on, and a device that forbids the camera
		// cannot be asked. Both leave going on without the picture.
		Stage::Checking | Stage::Restricted => without_and_back(words, prefix, actions, false),
		// The OS's dialog is up, or was meant to be. A phone that never puts
		// it up must not leave the player with nothing but leaving: the hunt
		// without the picture is always theirs to choose.
		Stage::Asking => without_and_back(words, prefix, actions, true),
		Stage::Denied => {
			View()
				.child(
					LedgerButton::new(words.camera_allow())
						.test_id(format!("{prefix}-camera-allow"))
						.on_press(press(actions.allow.clone())),
				)
				.child(gap(10))
				.child(without_and_back(words, prefix, actions, true))
		}
		Stage::Blocked | Stage::Waiting => {
			let (primary, secondary, primary_id, secondary_id) = if stage == Stage::Waiting {
				(
					LedgerButton::new(words.camera_check()),
					LedgerButton::new(words.camera_settings()).quiet(),
					format!("{prefix}-camera-check"),
					format!("{prefix}-camera-settings"),
				)
			} else {
				(
					LedgerButton::new(words.camera_settings()),
					LedgerButton::new(words.camera_check()).quiet(),
					format!("{prefix}-camera-settings"),
					format!("{prefix}-camera-check"),
				)
			};
			let (press_primary, press_secondary) = if stage == Stage::Waiting {
				(actions.check.clone(), actions.settings.clone())
			} else {
				(actions.settings.clone(), actions.check.clone())
			};
			View()
				.child(primary.test_id(primary_id).on_press(press(press_primary)))
				.child(gap(10))
				.child(
					secondary
						.test_id(secondary_id)
						.on_press(press(press_secondary)),
				)
				.child(gap(10))
				.child(without_and_back(words, prefix, actions, true))
		}
		// Neither is ever drawn: the panel only stands where a question does.
		Stage::Closed | Stage::Open => View(),
	}
}

/// Going on without the picture, and the way back: the pair every panel that
/// is not the OS's own prompt offers. `quiet` keeps them out of the primary
/// button's way.
fn without_and_back(words: &dyn Messages, prefix: &str, actions: &Actions, quiet: bool) -> Element {
	let without = LedgerButton::new(words.camera_without()).detail(words.camera_without_detail());
	let without = if quiet { without.quiet() } else { without };
	View()
		.child(
			without
				.test_id(format!("{prefix}-camera-without"))
				.on_press(press(actions.without.clone())),
		)
		.child(gap(10))
		.child(
			LedgerButton::new(words.common_back())
				.quiet()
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
		assert!(gate.answer(checked, Some(Access::Granted)));
		assert_eq!(gate.stage(), Stage::Open);
		assert!(gate.granted());
		assert!(
			gate.ask(Question::Request, 1.0).is_none(),
			"a granted camera is not asked for a second time"
		);
	}

	#[test]
	fn a_check_that_cannot_tell_a_grant_from_a_refusal_leaves_the_question_to_the_os() {
		for access in [Some(Access::CanAsk), Some(Access::CannotAsk), None] {
			let mut gate = asking();
			let checked = gate.ask(Question::Check, 0.0).expect("checked");
			assert!(gate.answer(checked, access));
			assert!(
				must_ask(access),
				"{access:?} must go on to the OS's own question"
			);
			assert!(!gate.is_open());
			assert_ne!(
				gate.stage(),
				Stage::Checking,
				"the look has been answered, so nothing is still checked"
			);
		}
		assert!(!must_ask(Some(Access::Granted)));
		assert!(!must_ask(Some(Access::Unsupported)));
		assert!(!must_ask(Some(Access::Restricted)));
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
		assert_eq!(gate.stage(), Stage::Denied);
		assert!(gate.pending.is_none(), "nothing is still in flight");
		assert!(
			!gate.answer(checked, Some(Access::Granted)),
			"the answer to the abandoned look is stale"
		);
		assert_eq!(
			gate.stage(),
			Stage::Denied,
			"a late grant starts nothing on its own"
		);

		// The player's own press asks again, and this time the OS answers.
		let asked = gate
			.ask(Question::Request, LOOK_SECONDS + 1.0)
			.expect("asked");
		assert_eq!(gate.stage(), Stage::Asking);
		assert!(gate.answer(asked, Some(Access::Granted)));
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
		assert!(
			!gate.answer(first, Some(Access::Granted)),
			"the replaced look's answer is stale"
		);
		assert!(!gate.is_open());
		assert!(gate.answer(second, Some(Access::Granted)));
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
		assert_eq!(gate.stage(), Stage::Denied);
		assert!(!gate.is_open());
		assert!(
			!gate.answer(asked, Some(Access::Granted)),
			"the prompt's answer arrives for an abandoned question"
		);
		assert_eq!(gate.stage(), Stage::Denied);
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
		assert!(gate.due(5.0, 5.0, true).is_none());
	}

	#[test]
	fn a_background_look_does_not_raise_the_panel() {
		let mut gate = asking();
		let asked = gate.ask(Question::Status, 0.0).expect("asked");
		assert_eq!(gate.stage(), Stage::Closed);
		assert!(gate.answer(asked, Some(Access::Granted)));
		assert_eq!(gate.stage(), Stage::Open);
	}

	#[test]
	fn a_granted_camera_opens_the_gate_at_once() {
		let mut gate = asking();
		assert_eq!(gate.stage(), Stage::Closed);
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		assert_eq!(gate.stage(), Stage::Asking);

		assert!(gate.answer(asked, Some(Access::Granted)));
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

		gate.settings_opened(2.0);
		assert_eq!(gate.stage(), Stage::Waiting);

		// Still off: the gate waits rather than pretending it was asked.
		let asked = gate.ask(Question::Status, 3.0).expect("asked");
		gate.answer(asked, Some(Access::CannotAsk));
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
		assert!(!gate.answer(first, Some(Access::CannotAsk)));
		assert_eq!(gate.stage(), Stage::Open);
		assert!(gate.without());
	}

	#[test]
	fn a_prompt_that_could_not_be_put_up_is_offered_again() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		assert!(gate.answer(asked, None));

		assert_eq!(gate.stage(), Stage::Denied);
		assert!(gate.pending.is_none());
		let again = gate.ask(Question::Request, 1.0).expect("asked again");
		assert!(again > asked);
	}

	#[test]
	fn a_look_that_could_not_be_put_up_leaves_the_os_question_to_the_press() {
		let mut gate = asking();
		let checked = gate.ask(Question::Check, 0.0).expect("checked");
		assert!(gate.answer(checked, None));
		assert_eq!(gate.stage(), Stage::Denied);
		assert!(gate.pending.is_none());
		assert!(must_ask(None), "a failed look is put to the OS");
	}

	#[test]
	fn the_gate_watches_the_settings_and_a_pictureless_session_on_its_own_clock() {
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::CannotAsk));
		gate.settings_opened(10.0);

		// The settings are looked at once a second, not every frame.
		assert_eq!(gate.due(0.5, 10.5, false), None);
		assert_eq!(gate.due(0.5, 11.0, false), Some(Question::Status));
		let asked = gate.ask(Question::Status, 11.0).expect("asked");
		assert_eq!(gate.due(1.0, 12.0, false), None, "one question at a time");
		gate.answer(asked, Some(Access::CannotAsk));

		// A live session without the picture is watched every four seconds,
		// and only for a minute.
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::Granted));
		assert_eq!(gate.due(3.0, 3.0, true), None);
		assert_eq!(gate.due(1.0, 4.0, true), Some(Question::Status));
		gate.answer(gate.asked(), Some(Access::Granted));
		for second in 0..30 {
			let at = 4.0 + f64::from(second) * 2.0;
			gate.due(2.0, at, true);
			if let Some(question) = gate.due(0.0, at, true) {
				gate.ask(question, at);
				gate.answer(gate.asked(), Some(Access::Granted));
			}
		}
		assert_eq!(
			gate.due(2.0, 70.0, true),
			None,
			"the watch gives up after a minute"
		);

		// A player who chose the sensors is never watched.
		let mut gate = asking();
		let asked = gate.ask(Question::Request, 0.0).expect("asked");
		gate.answer(asked, Some(Access::CannotAsk));
		gate.without_camera();
		assert_eq!(gate.due(60.0, 60.0, true), None);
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
		let owner = reactive_graph::owner::Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					View().class("relative w-full h-screen").child(super::panel(
						&crate::l10n::En,
						Stage::Blocked,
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
		let waiting_owner = reactive_graph::owner::Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				waiting_owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					View().class("relative w-full h-screen").child(super::panel(
						&crate::l10n::En,
						Stage::Waiting,
						"rift",
						&waiting,
					))
				})
			},
			390.0,
			844.0,
		)
		.expect("the waiting panel mounts");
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
		let owner = reactive_graph::owner::Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					View().class("relative w-full h-screen").child(super::panel(
						&crate::l10n::En,
						Stage::Asking,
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
		let owner = reactive_graph::owner::Owner::new();
		let mut tester = WidgetTester::new(
			move || {
				owner.with(|| {
					crate::l10n::L10n::new(&[]).provide();
					View().class("relative w-full h-screen").child(super::panel(
						&crate::l10n::En,
						Stage::Checking,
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
