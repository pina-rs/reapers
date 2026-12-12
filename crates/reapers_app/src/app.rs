//! The game, started: the state, the router, and the arrival.

use std::cell::RefCell;
use std::time::Duration;

use leptoskit::prelude::*;
use leptoskit::reactive::owner::Owner;
use leptoskit::reactive::owner::provide_context;
use leptoskit::reactive::owner::use_context;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use leptoskit::reactive::traits::GetUntracked;
#[cfg(all(target_arch = "wasm32", feature = "web"))]
use leptoskit::reactive::traits::Set;

use crate::l10n::AppTranslations;
use crate::l10n::L10n;
use crate::l10n::Messages;
use crate::platform;
use crate::routes::Navigation;
use crate::routes::Route;
use crate::sound::Score;
use crate::state::Books;
use crate::state::Game;

/// How long the arrival's sweep takes, and how long a reduced-motion
/// arrival holds its still.
const ARRIVAL: Duration = Duration::from_millis(1800);
const STILL: Duration = Duration::from_millis(250);

/// The arrival never hides loading or recovery for longer than this.
const CEILING: Duration = Duration::from_secs(4);

thread_local! {
	/// The active locale's messages, for non-render callbacks (tickers, async
	/// handlers) that run outside a reactive owner.
	static MESSAGES: RefCell<&'static dyn Messages> = RefCell::new(&crate::l10n::En);
}

/// The active locale's messages, for code running outside a component render.
pub fn messages() -> &'static dyn Messages {
	MESSAGES.with_borrow(|messages| *messages)
}

/// Owns each render's [`on_cleanup`](leptoskit::reactive::owner::on_cleanup) hooks
/// in a root of its own.
///
/// The next render runs under a fresh root before the previous root is
/// disposed: a screen that stays mounted keeps its reference count above zero
/// (no ticker restart or closure leak), while a screen left behind drops to
/// zero and shuts down its ticker and XR session. A root per render, rather
/// than a child of the app's root, matters because an owner keeps every child
/// it made: a long session at 120 redraws a second would retain one per frame.
///
/// leptoskit's screen state is provided by the mount, which is not an ancestor
/// of the render's root, so it is captured while the render is asked for and
/// provided again alongside the app's handles. [`ScreenState`] is what
/// `remember`, `Focus`, `Reveal` and `use_shortcut` read.
///
/// The app's own handles are provided for the build. A deferred region
/// (`For`, `Show`) is expanded after the build under the mount's owner, so it
/// sees the screen state but not those handles; no region in the game reads
/// them today.
///
/// [`ScreenState`]: leptoskit::native::remember::ScreenState
pub struct RenderScope {
	/// The owner that owns the app's lasting state. Renders do not run under
	/// it; holding it keeps that owner, and its state, alive.
	_root: Owner,
	current: std::sync::Mutex<Option<Owner>>,
}

impl RenderScope {
	pub const fn new(root: Owner) -> Self {
		Self {
			_root: root,
			current: std::sync::Mutex::new(None),
		}
	}

	pub fn render(&self, build: impl FnOnce() -> Element) -> Element {
		let screen_state = use_context::<leptoskit::native::remember::ScreenState>();
		let next = Owner::new_root(None);
		let element = next.with(|| {
			if let Some(state) = &screen_state {
				state.provide();
			}
			build()
		});
		let previous = self
			.current
			.lock()
			.expect("the render owner is not poisoned")
			.replace(next);
		if let Some(previous) = previous {
			previous.dispose();
		}
		element
	}
}

/// The game, started, and the handles every render provides to its own owner.
pub struct Started {
	/// The game.
	pub game: Game,
	/// The route stack.
	pub navigation: Navigation,
	/// The active strings.
	l10n: L10n,
	/// The owner that owns the strings, game and lasting state.
	_root: Owner,
}

impl Started {
	/// Provides the strings, router and game to the current owner.
	pub fn provide(&self) {
		self.l10n.provide();
		provide_context(self.navigation.clone());
		provide_context(self.game);
	}
}

/// Starts the game in the current reactive owner: the strings, the state,
/// the router (from the address bar in a browser), and the arrival.
///
/// # Panics
///
/// Panics when called outside an owner: the game and strings have to outlive
/// every render, so the caller makes the owner that holds them.
pub fn start(navigation: Navigation) -> Started {
	use leptoskit_l10n::Translations as _;

	let root = Owner::current().expect("app::start runs inside an owner");

	let preferred = preferred_locales();
	let l10n = L10n::new(&preferred);
	let chosen = AppTranslations::messages(&l10n.locale());
	MESSAGES.with_borrow_mut(|messages| *messages = chosen);
	l10n.provide();
	crate::screens::install_navigation(navigation.clone());
	provide_context(navigation.clone());
	let game = Game::start();
	install_escape_handler(game);
	game.play(Score::Sanctum);
	platform::spawn(arrive(game));
	Started {
		game,
		navigation,
		l10n,
		_root: root,
	}
}

#[cfg(all(target_arch = "wasm32", feature = "web"))]
fn install_escape_handler(game: Game) {
	use std::cell::Cell;

	use wasm_bindgen::JsCast as _;
	use wasm_bindgen::prelude::Closure;

	thread_local! {
		static INSTALLED: Cell<bool> = const { Cell::new(false) };
	}
	if INSTALLED.replace(true) {
		return;
	}
	let Some(window) = web_sys::window() else {
		return;
	};
	let on_key =
		Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
			if event.key() == "Escape" && game.overlay.get_untracked().is_some() {
				game.overlay.set(None);
				event.prevent_default();
			}
		});
	let _ = window.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref());
	on_key.forget();
}

#[cfg(not(all(target_arch = "wasm32", feature = "web")))]
fn install_escape_handler(_game: Game) {}

/// Lifts the arrival once its sweep has run and the books are open, or at
/// the ceiling, whichever comes first.
async fn arrive(game: Game) {
	let sweep = if platform::reduced_motion() {
		STILL
	} else {
		ARRIVAL
	};
	let step = Duration::from_millis(100);
	let mut waited = Duration::ZERO;
	loop {
		let opened = !matches!(game.books.get_untracked(), Books::Opening);
		if (waited >= sweep && opened) || waited >= CEILING {
			break;
		}
		if !platform::sleep(step).await {
			break;
		}
		waited += step;
	}
	game.arrived.set(true);
}

/// The router for this host: the browser's address, or home.
pub fn navigation() -> Navigation {
	#[cfg(all(target_arch = "wasm32", feature = "web"))]
	{
		Navigation::from_browser().unwrap_or_else(|_| Navigation::new(Route::Index))
	}
	#[cfg(not(all(target_arch = "wasm32", feature = "web")))]
	{
		Navigation::new(Route::Index)
	}
}

fn preferred_locales() -> Vec<leptoskit_l10n::Locale> {
	#[cfg(all(target_arch = "wasm32", feature = "web"))]
	{
		leptoskit_l10n::browser_locales()
	}
	#[cfg(not(all(target_arch = "wasm32", feature = "web")))]
	{
		Vec::new()
	}
}

/// The whole interface: the current route inside its layouts.
pub fn screen(navigation: &Navigation) -> Element {
	navigation.render()
}
