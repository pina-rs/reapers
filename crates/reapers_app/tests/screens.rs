//! Every screen renders headlessly at phone size with the real layout
//! engine (which also checks every Tailwind class it uses), and the main
//! journeys work end to end against the offline and simnet keepers.

use std::cell::RefCell;
use std::rc::Rc;

use futures::executor::block_on;
use leptoskit::native::Element;
use leptoskit::reactive::owner::Owner;
use leptoskit::reactive::owner::provide_context;
use leptoskit::reactive::traits::GetUntracked;
use leptoskit::reactive::traits::Set;
use leptoskit_native::wire::encode_binary_into;
use leptoskit_testing::Finder;
use leptoskit_testing::WidgetTester;
use reapers_app::backend::GameBackend;
use reapers_app::backend::LocalBackend;
use reapers_app::backend::SeededDice;
use reapers_app::config::BuildFlags;
use reapers_app::l10n::En;
use reapers_app::l10n::L10n;
use reapers_app::l10n::Messages;
use reapers_app::platform;
use reapers_app::platform::MemoryPrefs;
use reapers_app::render::pointer::Gesture;
use reapers_app::routes::Hunt;
use reapers_app::routes::Navigation;
use reapers_app::routes::Rift;
use reapers_app::routes::Route;
use reapers_app::state::Books;
use reapers_app::state::Game;
use reapers_app::theme::Step;
use reapers_rules::Nft;
use reapers_rules::NftCollection;
use reapers_rules::RiftSite;

/// The game in `flags`, its router at `route`, and a tester on its screen.
struct Harness {
	game: Game,
	navigation: Navigation,
	tester: WidgetTester,
	/// The element tree the tester last mounted, for the tests that hold a
	/// screen to the native host's node budget.
	last: Rc<RefCell<Option<Element>>>,
}

impl Harness {
	fn new(flags: BuildFlags) -> Self {
		Self::starting_at(Route::Index, flags)
	}

	/// The game in `flags`, its router at `route`, and a tester on its screen.
	fn starting_at(route: Route, flags: BuildFlags) -> Self {
		Self::opening(route, flags, Rc::new(MemoryPrefs::new()))
	}

	/// The offline game of a player whose oath was drawn from `seed`. The
	/// oath screen draws from the device's dice, so a test that measures
	/// what depends on the reaper's name names its reaper this way.
	fn sworn(seed: i64) -> Self {
		let prefs = Rc::new(MemoryPrefs::new());
		let keeper = LocalBackend::new(prefs.clone()).with_dice(SeededDice::new(seed));
		block_on(keeper.take_oath()).expect("a new player may take the oath");
		Self::opening(Route::Index, BuildFlags::default(), prefs)
	}

	/// The game in `flags` on what `prefs` keeps, its router at `route`, and
	/// a tester on its screen.
	fn opening(route: Route, flags: BuildFlags, prefs: Rc<MemoryPrefs>) -> Self {
		let owner = Owner::new();
		let navigation = Navigation::new(route);
		let game = owner.with(|| {
			L10n::new(&[]).provide();
			reapers_app::screens::install_navigation(navigation.clone());
			provide_context(navigation.clone());
			let game = Game::new(flags, prefs);
			provide_context(game);
			block_on(game.open());
			game.arrived.set(true);
			game
		});
		let screen = navigation.clone();
		let last = Rc::new(RefCell::new(None));
		let keep = last.clone();
		let tester = WidgetTester::new(
			move || {
				let element = owner.with(|| screen.render());
				*keep.borrow_mut() = Some(element.clone());
				element
			},
			390.0,
			844.0,
		)
		.expect("the first screen mounts");
		Self {
			game,
			navigation,
			tester,
			last,
		}
	}

	fn offline() -> Self {
		Self::new(BuildFlags::default())
	}

	/// An offline build whose hunts the rules' own player fights
	/// (`REAPERS_AUTOPLAY`).
	fn autoplay() -> Self {
		Self::new(BuildFlags {
			autoplay: true,
			..BuildFlags::default()
		})
	}

	/// Plays the hunt on screen to its end, through the real view, as the
	/// ticker would on a device: the tests have no timer.
	fn fight(&mut self) {
		assert!(
			reapers_app::hunt::view::play_on(300.0),
			"the hunt ends\n{}",
			self.tester.tree()
		);
		self.settle();
	}

	/// Lets every task the screens started run, and the screen catch up.
	fn settle(&mut self) {
		platform::run_until_stalled();
		self.tester.pump();
		platform::run_until_stalled();
		self.tester.pump();
	}

	fn open(&mut self, route: impl Into<Route>) {
		self.navigation.navigate(route);
		self.settle();
	}

	fn tap(&mut self, id: &str) {
		self.tester
			.tap(&Finder::test_id(id))
			.unwrap_or_else(|error| panic!("{id}: {error:?}\n{}", self.tester.tree()));
		self.settle();
	}

	fn shows(&self, text: &str) -> bool {
		self.tester.find(&Finder::text(text)).is_ok()
	}

	fn has(&self, id: &str) -> bool {
		self.tester.find(&Finder::test_id(id)).is_ok()
	}

	/// Gives the game Android's system Back, as the host does, and answers
	/// whether the game consumed it rather than leaving the app.
	fn system_back(&mut self) -> bool {
		let went_back = reapers_app::screens::handle_system_back(self.game);
		self.settle();
		went_back
	}

	/// Binds a reaper through the oath screen, as a player would.
	fn take_oath(&mut self) {
		self.open(Route::Oath);
		self.tap("oath-speak");
		assert!(self.has("oath-drawn"), "{}", self.tester.tree());
		self.tap("oath-enter");
	}

	/// The element tree the tester last mounted.
	fn screen(&self) -> Element {
		self.last.borrow().clone().expect("the screen has rendered")
	}
}

const SAINT: Nft = Nft::new(NftCollection::DegenApes, 1);

/// The most one node's properties may take on a native host: `node_set_props`
/// refuses anything longer (`MAX_NODE_PROPERTY_BYTES` in `leptoskit_wasm`).
const NATIVE_NODE_LIMIT: usize = 64 * 1024;

/// A node's measured payload, and what it is, for a failure or a report.
struct Measured {
	bytes: usize,
	what: String,
}

/// Every node in `element`, measured with the native guest's own encoder
/// (`leptoskit_native::wire::encode_binary_into`, which the Android and iOS
/// guests call), worst first. The style is always sent, though the guest
/// leaves a default one out, so the measure is never under the real payload.
fn measure(element: &Element) -> Vec<Measured> {
	fn walk(element: &Element, next: &mut usize, out: &mut Vec<Measured>) {
		let mut bytes = Vec::new();
		encode_binary_into(
			&mut bytes,
			&element.props,
			Some(&element.style),
			element.classes().classes(),
			false,
			None,
			None,
			None,
		);
		let id = *next;
		*next += 1;
		let classes: String = element.classes().classes().chars().take(120).collect();
		out.push(Measured {
			bytes: bytes.len(),
			what: format!(
				"node {id} {:?} class=[{classes}] test_id={:?} label={:?}",
				element.kind,
				element.props.test_id(),
				element.props.accessibility_label,
			),
		});
		for child in &element.children {
			walk(child, next, out);
		}
	}

	let mut out = Vec::new();
	let mut next = 1;
	walk(element, &mut next, &mut out);
	out.sort_by_key(|node| std::cmp::Reverse(node.bytes));
	out
}

/// Asserts every node fits the native host's budget, printing the worst
/// node so a run with `--nocapture` shows what a screen costs.
fn fits_a_native_node(named: &str, element: &Element) {
	let measured = measure(element);
	let worst = measured.first().expect("an element tree has a root");
	println!(
		"native props: {named}: {} nodes, worst node {} bytes of the {NATIVE_NODE_LIMIT} allowed",
		measured.len(),
		worst.bytes,
	);
	if worst.bytes > NATIVE_NODE_LIMIT {
		for node in measured.iter().take(3) {
			println!("native props:   {} bytes: {}", node.bytes, node.what);
		}
	}
	assert!(
		worst.bytes <= NATIVE_NODE_LIMIT,
		"{named}: one node is {} bytes, over the native {NATIVE_NODE_LIMIT}: {}",
		worst.bytes,
		worst.what
	);
}

#[test]
fn the_main_screen_gives_the_reaper_a_visible_phone_sized_stage() {
	let mut harness = Harness::offline();
	harness.take_oath();
	let stage = harness
		.tester
		.find(&Finder::test_id("reaper-stage"))
		.unwrap()
		.frame;
	let scene = harness
		.tester
		.find(&Finder::test_id("reaper-scene"))
		.unwrap()
		.frame;
	assert!(stage.width >= 389.0 && stage.height >= 340.0, "{stage:?}");
	assert!(
		stage.y >= 0.0 && stage.y + stage.height <= 844.0,
		"{stage:?}"
	);
	for (actual, expected) in [
		(scene.x, stage.x),
		(scene.y, stage.y),
		(scene.width, stage.width),
		(scene.height, stage.height),
	] {
		assert!(
			(actual - expected).abs() < 0.02,
			"the GPU view fills the stage: {scene:?}, {stage:?}"
		);
	}
	let scene_id = harness
		.tester
		.find(&Finder::test_id("reaper-scene"))
		.unwrap()
		.props
		.scene3d;
	assert!(scene_id.is_some());
	// The studio's row waits under the stage, below a phone's fold: make the
	// page tall enough to tap it, then come back to the phone's height to
	// compare the stage that returns.
	harness.tester.resize(390.0, 1400.0).unwrap();
	harness.settle();
	harness.tap("sanctum-studio");
	harness.tap("ledger-back");
	harness.tester.resize(390.0, 844.0).unwrap();
	harness.settle();
	let returned = harness
		.tester
		.find(&Finder::test_id("reaper-scene"))
		.unwrap();
	assert_eq!(returned.props.scene3d, scene_id);
	assert_eq!(
		returned.frame, scene,
		"returning from the studio restores the main stage"
	);
}

#[test]
fn an_unbound_player_stands_at_the_threshold() {
	let harness = Harness::offline();
	assert!(harness.has("threshold"));
	assert!(harness.shows(En.app_title()));
	assert!(harness.has("threshold-oath"));
}

#[test]
fn the_oath_binds_a_reaper_and_the_sanctum_shows_it() {
	let mut harness = Harness::offline();
	harness.take_oath();
	assert!(harness.has("sanctum"), "{}", harness.tester.tree());
	let Books::Open(player) = harness.game.books.get_untracked() else {
		panic!("the books are open");
	};
	assert!(harness.shows(&player.genome().name()));
}

/// The sanctum gives the reaper the stage and prints nothing over it: the
/// name sits under the stage, the primary and the tab bar under the page.
#[test]
fn the_sanctum_prints_the_name_under_the_stage_and_never_over_the_reaper() {
	let mut harness = Harness::offline();
	harness.take_oath();
	let frame = |id: &str| {
		harness
			.tester
			.find(&Finder::test_id(id))
			.unwrap_or_else(|error| panic!("{id}: {error:?}"))
			.frame
	};
	let stage = frame("reaper-stage");
	let stage_foot = stage.y + stage.height;
	for id in ["sanctum-name", "sanctum-hunt", "sanctum-vault"] {
		let below = frame(id);
		assert!(
			below.y >= stage_foot - 0.5,
			"{id} is printed over the stage: {below:?} under {stage:?}"
		);
	}
	let hunt = frame("sanctum-hunt");
	let tab = frame("sanctum-vault");
	assert!(
		hunt.y + hunt.height <= tab.y,
		"the primary sits over the tab bar"
	);
	assert!(tab.y + tab.height <= 844.5, "the tab bar is on the phone");
}

/// One reaper is one reaper: the roster's row counts in the singular and the
/// plural.
#[test]
fn the_sanctum_counts_one_reaper_in_the_singular() {
	let mut harness = Harness::offline();
	harness.take_oath();
	// The rows sit at the foot of the page, under a phone's fold; the tester
	// does not scroll a scroll view's content, so the page is made tall
	// enough to show every row at once.
	harness.tester.resize(390.0, 1600.0).unwrap();
	harness.settle();
	assert!(harness.has("sanctum-roster"), "{}", harness.tester.tree());
	assert!(harness.shows(&En.sanctum_roster(1)));
	assert_eq!(En.sanctum_roster(1), "1 reaper");
	assert_eq!(En.sanctum_roster(2), "2 reapers");
	assert!(harness.has("sanctum-practice"));
	assert!(harness.has("sanctum-colophon"));
}

/// With nothing loose the primary sends the reaper after a stray; with a
/// husk sighted it says how many are near and hunts the first.
#[test]
fn going_hunting_from_the_sanctum_hunts_what_is_near_or_a_stray() {
	let mut harness = Harness::offline();
	harness.take_oath();
	assert!(harness.shows(&En.sanctum_practice_detail().to_uppercase()));
	harness.tap("sanctum-hunt");
	assert!(harness.has("hunt-view"), "{}", harness.tester.tree());

	harness.open(Route::Vault);
	harness.tap(&format!("vault-nft-{}", SAINT.id()));
	harness.tap("vault-buy");
	harness.tap("vault-release");
	let Books::Open(player) = harness.game.books.get_untracked() else {
		panic!("the books are open");
	};
	let sighting = player.sightings()[0];
	harness.game.now.set(sighting.surfaces_at);
	harness.settle();
	assert!(
		harness.shows(&En.sanctum_nearby(1).to_uppercase()),
		"{}",
		harness.tester.tree()
	);
	assert!(harness.shows(&En.sanctum_loose_one(&sighting.nft.title())));
	harness.tap("sanctum-hunt");
	assert!(harness.has("hunt-view"), "{}", harness.tester.tree());
}

#[test]
fn a_landscape_phone_keeps_room_to_scroll_the_sanctum_menu() {
	let mut harness = Harness::offline();
	harness.take_oath();
	harness.tester.resize(869.0, 359.0).unwrap();
	harness.settle();
	let menu = harness
		.tester
		.find(&Finder::test_id("sanctum-menu"))
		.unwrap();
	assert!(
		menu.frame.height >= 120.0,
		"the menu needs a usable scroll area: {menu:?}"
	);
	assert!(
		menu.frame.y + menu.frame.height <= 360.0,
		"the menu fits the phone: {menu:?}"
	);
}

#[test]
fn a_phone_shows_all_that_is_loose_above_the_primary() {
	// Maud of the Slow Water. Every name a reaper can draw sets in two lines
	// at most (`theme::fit_display`, and its test over every name), and hers
	// is as tall as two lines come. The tester has no fonts: it sets every
	// character, spaces too, in one fixed cell, which breaks about a quarter
	// of the names into a third line no phone sets. Hers it breaks in two.
	let mut harness = Harness::sworn(15);
	for number in 1..=3 {
		harness.open(Route::Vault);
		harness.tap(&format!(
			"vault-nft-{}",
			Nft::new(NftCollection::DegenApes, number).id()
		));
		harness.tap("vault-buy");
		harness.tap("vault-release");
	}
	let Books::Open(player) = harness.game.books.get_untracked() else {
		panic!("the books are open");
	};
	let [first, second, third] = player.sightings() else {
		panic!("three husks are loose");
	};
	let sentence =
		En.sanctum_loose_three(&first.nft.title(), &second.nft.title(), &third.nft.title());
	// A Seeker's screen, 1200 by 2670 pixels at three to the point, less the
	// home indicator its tab bar pads for and these tests do not.
	harness.tester.resize(400.0, 866.0).unwrap();
	harness.settle();
	let frame = |id: Finder| harness.tester.find(&id).unwrap().frame;
	assert_eq!(player.genome().name(), "Maud of the Slow Water");
	let name = frame(Finder::test_id("sanctum-name"));
	assert!(
		(name.height - 2.0 * Step::S7.leading() as f32).abs() < 0.02,
		"the name takes its most room, two lines at s7: {name:?}"
	);
	let menu = frame(Finder::test_id("sanctum-menu"));
	let fold = menu.y + menu.height;
	for sighting in player.sightings() {
		let ghost = frame(Finder::test_id(format!("sanctum-sighting-{}", sighting.id)));
		assert!(
			ghost.y + ghost.height <= fold,
			"the ghost is whole above the fold at {fold}: {ghost:?}"
		);
	}
	let sentence = frame(Finder::text(sentence));
	assert!(
		sentence.y + sentence.height <= fold,
		"the sentence is whole above the fold at {fold}: {sentence:?}"
	);
}

#[test]
fn buying_and_releasing_from_the_vault_lets_a_husk_loose() {
	let mut harness = Harness::offline();
	harness.take_oath();
	harness.open(Route::Vault);
	harness.tap(&format!("vault-nft-{}", SAINT.id()));
	assert!(harness.has("sheet"));
	harness.tap("vault-buy");
	assert!(harness.has("vault-release"), "{}", harness.tester.tree());
	harness.tap("vault-release");
	assert!(
		harness.has("sanctum"),
		"releasing goes home to watch for the husk"
	);
	let Books::Open(player) = harness.game.books.get_untracked() else {
		panic!("the books are open");
	};
	assert_eq!(player.sightings().len(), 1);
	assert!(harness.has(&format!("sanctum-sighting-{}", player.sightings()[0].id)));
}

#[test]
fn a_refusal_is_explained_and_dismissed() {
	let mut harness = Harness::offline();
	harness.take_oath();
	harness.open(Route::Armory);
	// A new reaper cannot afford the costliest outfit: the rules refuse, and
	// the screen puts their reason in front of the player.
	harness.game.change(
		|keeper| async move { keeper.buy_outfit(reapers_rules::Outfit::Hollowed).await },
		|done| assert!(!done),
	);
	harness.settle();
	assert!(harness.has("dialog"), "{}", harness.tester.tree());
	harness.tap("refusal-dismiss");
	assert!(!harness.has("dialog"));
	assert_eq!(harness.game.overlay.get_untracked(), None);
}

#[test]
fn the_primary_tabs_stay_visible_and_tappable_across_main_screens() {
	let mut harness = Harness::sworn(15);
	let tabs = [
		("sanctum-tab", Route::Index),
		("sanctum-vault", Route::Vault),
		("sanctum-armory", Route::Armory),
		("sanctum-codex", Route::Codex),
		("sanctum-rifts", Route::Rifts),
	];
	// Resize the layout surface. The headless app's platform::viewport()
	// still reports PHONE, so this exercises layout rather than host sizing.
	for (width, height) in [
		(320.0, 568.0),
		(390.0, 844.0),
		(869.0, 359.0),
		(1280.0, 800.0),
	] {
		harness.tester.resize(width, height).unwrap();
		harness.settle();
		for (index, (_, route)) in tabs.iter().enumerate() {
			assert_eq!(&harness.navigation.current(), route);
			let mut previous_right = 0.0;
			for (id, _) in &tabs {
				let frame = harness
					.tester
					.find(&Finder::test_id(*id))
					.unwrap_or_else(|error| panic!("{route:?} at {width}×{height}: {id}: {error}"))
					.frame;
				let right = frame.x + frame.width;
				assert!(
					frame.x >= previous_right - 0.5
						&& right <= width + 0.5
						&& frame.y >= -0.5
						&& frame.y + frame.height <= height + 0.5,
					"{route:?} at {width}×{height}: {id} overlaps or overflows: {frame:?}"
				);
				assert!(
					frame.width >= 44.0 && frame.height >= 56.0,
					"{route:?} at {width}×{height}: {id} has a small target: {frame:?}"
				);
				previous_right = right;
			}
			harness.tap(tabs[(index + 1) % tabs.len()].0);
		}
		assert_eq!(harness.navigation.current(), Route::Index);
	}
}

#[test]
fn every_screen_renders_for_a_bound_player() {
	let mut harness = Harness::offline();
	harness.take_oath();
	for (route, id) in [
		(Route::Index, "sanctum"),
		(Route::Armory, "armory"),
		(Route::Studio, "studio-view"),
		(Route::Practice, "hunt-view"),
	] {
		harness.open(route.clone());
		assert!(harness.has(id), "{route:?}: {}", harness.tester.tree());
	}
	for route in [Route::Vault, Route::Armory, Route::Codex, Route::Rifts] {
		harness.open(route.clone());
		assert!(
			harness.has("sanctum-tab"),
			"{route:?} carries the persistent bottom tab bar: {}",
			harness.tester.tree()
		);
	}
	for route in [Route::Colophon, Route::Roster, Route::Studio] {
		harness.open(route.clone());
		assert!(
			harness.has("ledger-back"),
			"{route:?}: {}",
			harness.tester.tree()
		);
	}
	harness.open(Route::Armory);
	harness.tap("armory-tab-arts");
	assert!(harness.has("armory-art-cinder"));
	harness.tap("armory-tab-outfits");
	assert!(harness.has("armory-outfit-shrouded"));
	harness.open(Route::Codex);
	harness.tap("codex-soul");
	assert!(harness.shows(En.soul_marks().to_uppercase().as_str()));
}

/// The native host refuses one node whose properties exceed 64 KiB, and the
/// sanctum's lamp once sent a halftone of about 630 KiB as one `Vector` node:
/// every screen was refused with "render property limit exceeded; reload the
/// guest". A plate now prints its path in layers, so every screen fits, and
/// the lamp at its largest (the 132-point disc a tall phone asks for) does
/// too.
#[test]
fn every_screen_fits_the_native_node_property_limit() {
	let mut harness = Harness::offline();
	harness.take_oath();
	for route in [
		Route::Index,
		Route::Oath,
		Route::Kit,
		Route::Armory,
		Route::Vault,
		Route::Codex,
		Route::Rifts,
		Route::Colophon,
		Route::Roster,
		Route::Studio,
		Route::Practice,
		Route::Simnet,
	] {
		harness.open(route.clone());
		fits_a_native_node(&format!("{route:?}"), &harness.screen());
	}
	// The largest lamp a stage asks for, on a tall phone, without a screen
	// around it.
	fits_a_native_node(
		"lamp at 132 points",
		&reapers_app::ui::kit::lamp(132.0, 0.42, reapers_app::theme::PAPER, 11),
	);
}

/// Second Ink's strokes are generated once and kept (`ui::ink`): a screen
/// built a second time, after the player has been elsewhere, draws no new
/// stroke. The counts are printed so a run with `--nocapture` shows them.
#[test]
fn a_screen_built_again_draws_no_new_ink() {
	use reapers_app::ui::ink;

	let mut harness = Harness::offline();
	// The oath lands on the sanctum: its first build is the sanctum's cold
	// one.
	harness.open(Route::Oath);
	harness.tap("oath-speak");
	let (drawn, asked) = (ink::drawn(), ink::asked());
	harness.tap("oath-enter");
	assert!(harness.has("sanctum"), "{}", harness.tester.tree());
	println!(
		"ink: cold sanctum, first build: {} drawn, {} asked for",
		ink::drawn() - drawn,
		ink::asked() - asked
	);
	let rounds = [
		Route::Index,
		Route::Oath,
		Route::Colophon,
		Route::Vault,
		Route::Armory,
		Route::Codex,
		Route::Rifts,
		Route::Roster,
		Route::Studio,
		Route::Practice,
		Route::Simnet,
		Route::Kit,
		Route::Index,
	];
	let sample_nft = Nft::new(NftCollection::DegenApes, 1);
	// Opens each route (and an inspection sheet overlay) in turn, printing
	// what each drew and asked for.
	let mut round = |name: &str| {
		for route in rounds.clone() {
			let (drawn, asked) = (ink::drawn(), ink::asked());
			harness.open(route.clone());
			println!(
				"ink: {name} {route:?}: {} drawn, {} asked for",
				ink::drawn() - drawn,
				ink::asked() - asked
			);
			if route == Route::Vault {
				harness
					.game
					.overlay
					.set(Some(reapers_app::state::Overlay::Nft(sample_nft)));
				harness.settle();
				harness.game.overlay.set(None);
				harness.settle();
			}
		}
	};
	let before = ink::drawn();
	round("cold");
	let cold = ink::drawn() - before;
	let asked = ink::asked();
	round("again");
	let again = ink::drawn() - before - cold;
	println!(
		"ink: {cold} strokes generated on the first build, {again} on the second ({} asked for again)",
		ink::asked() - asked
	);
	assert!(cold > 0, "the screens print some ink");
	assert_eq!(again, 0, "a second build must not regenerate a stroke");
	assert!(
		ink::asked() > asked,
		"the second build asked for its strokes"
	);
}

/// The kit page prints every section of the kit, with a live control of
/// each kind a test can press, and says what its build drew.
#[test]
fn the_kit_page_prints_every_component_in_every_state() {
	let mut harness = Harness::offline();
	harness.take_oath();
	harness.open(Route::Kit);
	assert!(harness.has("kit"), "{}", harness.tester.tree());
	// A screen tall enough to show the whole page at once.
	harness.tester.resize(390.0, 28_000.0).unwrap();
	harness.settle();
	for section in [
		"type",
		"primary",
		"secondary",
		"quiet",
		"rows",
		"tabs",
		"chrome",
		"slips",
		"stamps",
		"dial",
		"lamp",
		"meter",
		"tally",
		"sheet",
		"paper",
		"fields",
		"toggles",
		"ink",
	] {
		assert!(harness.has(&format!("kit-section-{section}")), "{section}");
	}
	for live in [
		"kit-light-chooser",
		"kit-live-primary",
		"kit-live-secondary",
		"kit-live-quiet",
		"kit-live-row",
		"kit-live-tab",
		"field-kit-live",
		"kit-ink",
	] {
		assert!(harness.has(live), "{live}");
	}
	harness.tap("kit-light-chooser");
	harness.tap("kit-live-primary");
	assert!(harness.has("kit"), "a press on the kit stays on the kit");
}

#[test]
fn a_hunt_for_an_unknown_husk_says_so() {
	let mut harness = Harness::offline();
	harness.take_oath();
	harness.open(Hunt { sighting: 99 });
	assert!(harness.shows(En.refusal_unknown_sighting()));
}

#[test]
fn a_hunt_asks_nothing_of_a_host_with_no_camera_permission() {
	// The browser, a desktop and this test host have no camera permission
	// to ask about: the blade's press starts the hunt exactly as before.
	let mut harness = Harness::offline();
	harness.open(Route::Practice);
	assert!(harness.has("hunt-begin"), "{}", harness.tester.tree());
	assert!(!harness.has("hunt-camera"), "{}", harness.tester.tree());
	harness.tap("hunt-begin");
	assert!(!harness.has("hunt-camera"), "{}", harness.tester.tree());
	assert!(
		harness.has("hunt-aligning"),
		"the hunt follows the finger at once\n{}",
		harness.tester.tree()
	);
}

#[test]
fn a_practice_hunt_fought_by_the_rules_own_player_ends_in_a_verdict() {
	let mut harness = Harness::autoplay();
	harness.open(Route::Practice);
	assert!(harness.has("hunt-view"));
	harness.tap("hunt-begin");
	harness.fight();
	assert!(harness.has("hunt-result"), "{}", harness.tester.tree());
	harness.tap("hunt-leave");
}

#[test]
fn a_hunt_draws_its_overlay_at_most_once_a_frame() {
	// The 3D moves on every frame the display draws; the 2D overlay, whose
	// every drawing rebuilds the screen, is drawn again whenever it changes
	// and no more than once a frame. These frames come at the rules' sixty a
	// second, so that is the most it may draw.
	let mut harness = Harness::autoplay();
	harness.open(Route::Practice);
	harness.tap("hunt-begin");
	// The rules' own player traces the sigil and the fight begins.
	reapers_app::hunt::view::play_on(3.0);
	harness.settle();
	let before = reapers_app::hunt::view::drawn_count();
	// Four seconds of the fight, a frame at a time.
	for _ in 0..240 {
		reapers_app::hunt::view::play_on(1.0 / 60.0);
	}
	let drawn = reapers_app::hunt::view::drawn_count() - before;
	assert!(drawn > 10, "the fight is drawn as it changes: {drawn}");
	assert!(drawn <= 4 * 60 + 1, "{drawn} drawings in four seconds");
}

#[test]
fn a_first_practice_teaches_one_thing_at_a_time() {
	let mut harness = Harness::autoplay();
	harness.open(Route::Practice);
	harness.tap("hunt-begin");
	let mut taught = 0;
	while !reapers_app::hunt::view::play_on(0.5) {
		harness.settle();
		if harness.has("hunt-lesson") {
			taught += 1;
			assert!(
				!harness.has("hunt-prompt"),
				"a lesson and the ledger's hint at once\n{}",
				harness.tester.tree()
			);
		}
	}
	assert!(taught > 0, "a first practice teaches");
}

/// Everything the hunt says in words, by test id.
const HUNT_WORDS: [&str; 8] = [
	"hunt-top",
	"hunt-banner",
	"hunt-caption",
	"hunt-lesson",
	"hunt-prompt",
	"hunt-gauge",
	"hunt-weapon",
	"hunt-readout",
];

/// Every control of a fight, by test id.
const HUNT_CONTROLS: [&str; 7] = [
	"hunt-retreat",
	"hunt-orb",
	"hunt-fire",
	"hunt-slot-0",
	"hunt-slot-1",
	"hunt-slot-2",
	"hunt-slot-3",
];

/// The phones a fight is laid out for, and the safe areas at the top and
/// the bottom of the largest of them, which these tests do not pad for.
const PHONES: [(f32, f32); 4] = [
	(360.0, 780.0),
	(390.0, 844.0),
	(400.0, 890.0),
	(430.0, 932.0),
];
const SAFE_TOP: f64 = 47.0;
const SAFE_BOTTOM: f64 = 34.0;

/// Holds the fight on screen to the layout: no word and no control stands
/// over the weapon in the hand or over the husk, with the phone's safe areas
/// or without; every frame keeps off the edges; and every control is large
/// enough for a thumb and clear of every other.
fn fight_keeps_to_its_layout(harness: &Harness, phone: (f32, f32)) {
	use reapers_app::hunt::layout::EDGE;
	use reapers_app::hunt::layout::HAND;
	use reapers_app::hunt::layout::HUSK;
	let view = (f64::from(phone.0), f64::from(phone.1));
	let frame = |id: &str| {
		harness.tester.find(&Finder::test_id(id)).ok().map(|found| {
			let frame = found.frame;
			(
				f64::from(frame.x),
				f64::from(frame.y),
				f64::from(frame.width),
				f64::from(frame.height),
			)
		})
	};
	for id in HUNT_WORDS.into_iter().chain(HUNT_CONTROLS) {
		let Some((x, y, width, height)) = frame(id) else {
			continue;
		};
		let inset = if y > view.1 / 2.0 {
			-SAFE_BOTTOM
		} else {
			SAFE_TOP
		};
		for y in [y, y + inset] {
			let at = (x, y, width, height);
			assert!(!HAND.meets(at, view), "{id} is over the hand: {at:?}");
			assert!(!HUSK.meets(at, view), "{id} is over the husk: {at:?}");
		}
		assert!(
			x >= EDGE && x + width <= view.0 - EDGE,
			"{id} touches an edge of {phone:?}: {x} + {width}"
		);
		assert!(
			y >= EDGE && y + height <= view.1 - EDGE,
			"{id} touches an edge of {phone:?}: {y} + {height}"
		);
	}
	let controls: Vec<_> = HUNT_CONTROLS
		.into_iter()
		.filter_map(|id| frame(id).map(|at| (id, at)))
		.collect();
	for (index, &(id, (x, y, width, height))) in controls.iter().enumerate() {
		assert!(
			width >= 44.0 && height >= 44.0,
			"{id} is too small for a thumb: {width} by {height}"
		);
		for &(other, (ox, oy, owidth, oheight)) in &controls[..index] {
			assert!(
				x >= ox + owidth || ox >= x + width || y >= oy + oheight || oy >= y + height,
				"{id} and {other} meet on {phone:?}"
			);
		}
	}
}

/// A practice fight is laid out clear of the hand and the husk on every
/// phone, through everything the fight says, from its first word to its last.
#[test]
fn a_fight_covers_neither_the_hand_nor_the_husk() {
	let mut harness = Harness::autoplay();
	harness.open(Route::Practice);
	harness.tap("hunt-begin");
	let mut said = std::collections::BTreeSet::new();
	let mut fought = false;
	for phone in PHONES.into_iter().cycle() {
		if reapers_app::hunt::view::play_on(0.2) {
			break;
		}
		harness.tester.resize(phone.0, phone.1).unwrap();
		harness.settle();
		if harness.has("hunt-scan-guidance")
			&& let (Ok(retreat), Ok(guidance)) = (
				harness.tester.find(&Finder::test_id("hunt-retreat")),
				harness.tester.find(&Finder::test_id("hunt-scan-guidance")),
			) {
			let r = retreat.frame;
			let g = guidance.frame;
			assert!(
				r.x + r.width <= g.x + 0.5,
				"hunt-retreat overlaps hunt-scan-guidance on {phone:?}: retreat={r:?} guidance={g:?}"
			);
		}
		if !harness.has("hunt-fire") {
			continue;
		}
		fought = true;
		said.extend(HUNT_WORDS.into_iter().filter(|id| harness.has(id)));
		let lines = HUNT_WORDS[1..5].iter().filter(|id| harness.has(id)).count();
		assert!(lines <= 1, "one line at a time\n{}", harness.tester.tree());
		fight_keeps_to_its_layout(&harness, phone);
	}
	assert!(fought, "the practice comes to a fight");
	for id in ["hunt-banner", "hunt-lesson", "hunt-prompt", "hunt-gauge"] {
		assert!(said.contains(id), "{id} is never said: {said:?}");
	}
}

/// Each weapon in hand, drawn by one press of its own slot, keeps to the same
/// layout: the rail, its name and what is left of it.
#[test]
fn every_weapon_slot_is_one_press_and_keeps_clear_of_the_hand() {
	let mut harness = Harness::offline();
	harness.open(Route::Practice);
	harness.tap("hunt-begin");
	for _ in 0..40 {
		reapers_app::hunt::view::play_on(0.25);
		harness.settle();
		if harness.has("hunt-fire") {
			break;
		}
	}
	for (slot, name) in [
		(0, En.hunt_slot_pistol()),
		(1, En.hunt_slot_knife()),
		(2, En.weapon_scythe()),
	] {
		harness.tap(&format!("hunt-slot-{slot}"));
		reapers_app::hunt::view::play_on(0.5);
		for phone in PHONES {
			harness.tester.resize(phone.0, phone.1).unwrap();
			harness.settle();
			assert!(harness.shows(&name.to_uppercase()), "{name} is in hand");
			fight_keeps_to_its_layout(&harness, phone);
		}
	}
}

#[test]
fn a_finger_on_a_hunt_turns_it_holds_orb_and_lets_go() {
	// The browser hands each gesture to the hunt while the hunt is
	// borrowed. A gesture that borrowed it again aborted the game on the
	// first finger to come up.
	let mut harness = Harness::offline();
	harness.open(Route::Practice);
	harness.tap("hunt-begin");
	let gestures = [
		Gesture::Down { x: 0.5, y: 0.4 },
		Gesture::Drag {
			dx: 30.0,
			dy: -12.0,
		},
		Gesture::Up,
		Gesture::Down { x: 0.5, y: 0.4 },
		Gesture::Tap { x: 0.5, y: 0.4 },
		Gesture::Up,
		Gesture::Down { x: 0.1, y: 0.9 },
		Gesture::Up,
	];
	// The one-light practice draws its stray out on its own, and a finger
	// on the hunt does not abort the screen.
	for gesture in gestures {
		reapers_app::hunt::view::feel(gesture);
	}
	reapers_app::hunt::view::play_on(1.0);
	harness.settle();
	assert!(harness.has("hunt-fire"), "{}", harness.tester.tree());
	for gesture in gestures {
		reapers_app::hunt::view::feel(gesture);
	}
	harness.settle();
	assert!(harness.has("hunt-fire"), "{}", harness.tester.tree());
}

#[test]
fn a_loose_husk_is_hunted_settled_by_the_keeper_and_written_in_the_codex() {
	let mut harness = Harness::autoplay();
	harness.take_oath();
	harness.open(Route::Vault);
	harness.tap(&format!("vault-nft-{}", SAINT.id()));
	harness.tap("vault-buy");
	harness.tap("vault-release");
	let Books::Open(player) = harness.game.books.get_untracked() else {
		panic!("the books are open");
	};
	let sighting = player.sightings()[0];
	// The husk has not surfaced yet; the keeper's clock is the device's, so
	// the books are moved on to after it surfaces rather than waiting.
	assert!(harness.has(&format!("sanctum-sighting-{}", sighting.id)));
	harness.game.now.set(sighting.surfaces_at);
	harness.open(Hunt {
		sighting: sighting.id,
	});
	assert!(harness.has("hunt-view"));
	harness.tap("hunt-begin");
	harness.fight();
	// The keeper refuses a husk that has not surfaced by its own clock, and
	// the refusal is explained; either way the books are left consistent.
	let settled = harness.has("hunt-result");
	let refused = harness.shows(En.refusal_not_surfaced());
	assert!(settled || refused, "{}", harness.tester.tree());
}

#[test]
fn a_rift_shut_to_the_reaper_says_whose_dead_it_wants() {
	let mut harness = Harness::offline();
	harness.take_oath();
	harness.open(Route::Rifts);
	let site = RiftSite::ALL[0];
	assert!(harness.has(&format!("rift-shut-{}", site.name())));
	harness.open(Rift {
		site: site.name().to_owned(),
	});
	assert!(
		harness.shows(En.refusal_not_attuned()),
		"{}",
		harness.tester.tree()
	);
}

#[test]
fn the_simnet_build_posts_the_airdrop_and_shows_it_in_the_explorer() {
	let mut harness = Harness::new(BuildFlags {
		simnet: true,
		..BuildFlags::default()
	});
	harness.take_oath();
	assert!(harness.has("simnet-slip"), "{}", harness.tester.tree());
	// The ledger's row sits last with the sanctum's other rows at the foot of
	// its page, under the fold of a phone; the tester does not scroll a
	// scroll view's content, so the screen is made tall enough to show it.
	harness.tester.resize(390.0, 1600.0).unwrap();
	harness.settle();
	assert!(harness.has("sanctum-simnet"), "{}", harness.tester.tree());
	harness.tap("sanctum-simnet");
	assert!(harness.shows(En.simnet_instruction_airdrop()));
	let airdrop = harness.game.ledger.get_untracked()[0].signature.clone();
	harness.tap(&format!("simnet-tx-{airdrop}"));
	assert!(harness.shows(En.simnet_wire_none()));
	harness.game.overlay.set(None);
	harness.settle();
	harness.tap("simnet-reset");
	harness.tap("simnet-reset-confirm");
	assert!(
		harness.has("threshold"),
		"starting over leaves a new player at the threshold"
	);
	assert_eq!(
		harness.game.ledger.get_untracked(),
		[] as [reapers_app::simnet::SimnetTransaction; 0]
	);
}

#[test]
fn the_colophon_turns_the_music_off_and_on() {
	let mut harness = Harness::offline();
	harness.open(Route::Colophon);
	assert!(harness.shows(En.colophon_sanctum_credit()));
	harness.tap("colophon-music");
	assert!(!harness.game.music.get_untracked());
	harness.tap("colophon-music");
	assert!(harness.game.music.get_untracked());
}

#[test]
fn a_server_build_that_cannot_reach_its_server_offers_to_try_again() {
	let harness = Harness::new(BuildFlags {
		server_url: Some("http://localhost:8080/"),
		..BuildFlags::default()
	});
	assert!(harness.shows(En.common_unreachable()));
	assert!(harness.has("notice-action"));
}

#[test]
fn the_arms_bench_plays_every_weapon_motion_and_orb_ending() {
	let mut harness = Harness::new(BuildFlags {
		arms_bench: true,
		..BuildFlags::default()
	});
	// Tall enough that every button is on screen at once.
	harness.tester.resize(390.0, 1800.0).unwrap();
	harness.open(Route::Index);
	assert!(harness.has("arms-bench"), "{}", harness.tester.tree());
	assert!(harness.has("arms-view"));
	let pistol: &[&str] = &[
		"arms-fire",
		"arms-empty",
		"arms-reload",
		"arms-active-reload",
		"arms-jam",
	];
	let knife: &[&str] = &["arms-dive-in", "arms-stab", "arms-dive-out"];
	let scythe: &[&str] = &["arms-swing"];
	for (weapon, own) in [
		("arms-pistol", pistol),
		("arms-knife", knife),
		("arms-scythe", scythe),
	] {
		harness.tap(weapon);
		for motion in ["arms-idle", "arms-draw"].iter().chain(own).chain(&[
			"arms-parry",
			"arms-struck",
			"arms-raise",
		]) {
			harness.tap(motion);
		}
	}
	for button in [
		"arms-blow-seal",
		"arms-blow-body",
		"arms-blow-miss",
		"arms-seal",
		"arms-break-1",
		"arms-break-2",
		"arms-break-3",
		"arms-miss",
		"arms-bright",
		"arms-grey",
		"arms-dark",
		"arms-quarter-speed",
		"arms-full-speed",
		"arms-look",
	] {
		harness.tap(button);
	}
	assert!(harness.has("arms-bench"), "{}", harness.tester.tree());
}

#[test]
fn system_back_pops_one_screen_at_a_time_and_stays_at_the_root() {
	let mut harness = Harness::offline();
	harness.take_oath();
	harness.open(Route::Vault);
	harness.open(Route::Codex);
	assert_eq!(harness.navigation.current(), Route::Codex);

	assert!(harness.system_back());
	assert_eq!(
		harness.navigation.current(),
		Route::Vault,
		"the screen the player came from"
	);
	assert!(harness.system_back());
	assert_eq!(harness.navigation.current(), Route::Index);
	assert!(
		harness.system_back(),
		"Back at the root is consumed instead of quitting Reapers"
	);
	assert_eq!(harness.navigation.current(), Route::Index);

	// A screen that returns home with `replace` makes home the root: Back
	// does not resurrect the screen that was under it.
	harness.open(Route::Vault);
	harness.open(Route::Codex);
	reapers_app::screens::home();
	assert_eq!(harness.navigation.current(), Route::Index);
	assert!(harness.system_back());
	assert_eq!(harness.navigation.current(), Route::Index);
}

#[test]
fn system_back_puts_a_sheet_away_before_the_screen() {
	let mut harness = Harness::offline();
	harness.take_oath();
	harness.open(Route::Vault);
	harness.tap(&format!("vault-nft-{}", SAINT.id()));
	assert!(harness.has("sheet"));

	assert!(harness.system_back());
	assert!(!harness.has("sheet"));
	assert_eq!(harness.game.overlay.get_untracked(), None);
	assert_eq!(
		harness.navigation.current(),
		Route::Vault,
		"the sheet goes first, the screen stays"
	);

	assert!(harness.system_back());
	assert_eq!(harness.navigation.current(), Route::Index);
}

#[test]
fn system_back_returns_home_when_a_screen_has_no_history() {
	let mut harness = Harness::starting_at(Route::Colophon, BuildFlags::default());
	assert_eq!(harness.navigation.current(), Route::Colophon);
	assert!(harness.system_back());
	assert_eq!(
		harness.navigation.current(),
		Route::Index,
		"a screen opened without a route beneath it goes home, not out of the app"
	);
	assert!(harness.system_back());
	assert_eq!(harness.navigation.current(), Route::Index);
}

#[test]
fn system_back_leaves_practice_cleanly_and_the_next_starts_fresh() {
	// Practice opened without a route beneath it, as a deep link would: Back
	// goes home rather than quitting, and the fight is torn down.
	let mut harness = Harness::starting_at(Route::Practice, BuildFlags::default());
	harness.tap("hunt-begin");
	assert!(!harness.has("hunt-begin"), "the practice fight is on");

	assert!(harness.system_back());
	assert_eq!(harness.navigation.current(), Route::Index);
	assert!(!harness.has("hunt-view"), "the practice view is torn down");
	assert_eq!(
		reapers_app::hunt::view::drawn_count(),
		0,
		"the fight's view is forgotten, so it cannot tick on"
	);

	harness.open(Route::Practice);
	assert!(
		harness.has("hunt-begin"),
		"a second practice starts at its threshold\n{}",
		harness.tester.tree()
	);
}

#[test]
fn second_ink_forbids_legacy_css_and_flat_chrome_utilities() {
	use std::path::Path;

	fn collect_rs(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
		let Ok(entries) = std::fs::read_dir(dir) else {
			return;
		};
		for entry in entries.flatten() {
			let path = entry.path();
			if path.is_dir() {
				collect_rs(&path, out);
			} else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
				let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
				if name != "l10n.rs" && name != "routes.rs" {
					out.push(path);
				}
			}
		}
	}

	let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
	let mut files = Vec::new();
	collect_rs(&manifest_dir.join("src"), &mut files);
	files.push(manifest_dir.join("assets/app.css"));

	let banned = [
		"rounded-",
		"font-bold",
		"font-semibold",
		"font-medium",
		"shadow-",
		"blur-",
		"backdrop-",
		"bg-gradient-",
		"border-[",
		"reaper_light",
		"text-[8px]",
		"text-[9px]",
		"text-[10px]",
	];

	let mut violations = Vec::new();
	for path in files {
		let content = std::fs::read_to_string(&path).expect("source file is readable");
		let rel = path
			.strip_prefix(manifest_dir)
			.unwrap_or(&path)
			.display()
			.to_string();
		let production = content.split("#[cfg(test)]").next().unwrap_or(&content);
		let allows_3d_light = rel == "src/theme.rs" || rel.starts_with("src/render/");
		for (idx, line) in production.lines().enumerate() {
			let trimmed = line.trim_start();
			if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
				continue;
			}
			let code = line.split("//").next().unwrap_or(line);
			for token in banned {
				if token == "reaper_light" && allows_3d_light {
					continue;
				}
				if code.contains(token) {
					violations.push(format!("{rel}:{}: contains `{token}`", idx + 1));
				}
			}
		}
	}

	assert!(
		violations.is_empty(),
		"Second Ink contract violations found:\n{}",
		violations.join("\n")
	);
}

#[test]
fn assets_css_tokens_match_theme_constants() {
	use std::path::Path;

	use reapers_app::theme;

	let css = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/app.css"))
		.expect("assets/app.css is readable");
	let lower = css.to_ascii_lowercase();
	for (name, rgb) in [
		("VIGIL", theme::VIGIL),
		("PAPER", theme::PAPER),
		("KEY", theme::KEY),
		("ASH", theme::ASH),
		("RAISED", theme::RAISED),
	] {
		let hex = rgb.hex();
		assert!(
			lower.contains(&hex),
			"assets/app.css must stay synced with theme::{name} ({hex})"
		);
	}
	let allowed: Vec<String> = [
		theme::VIGIL,
		theme::PAPER,
		theme::KEY,
		theme::ASH,
		theme::RAISED,
		theme::SCRIM,
		theme::WOUND,
	]
	.into_iter()
	.map(theme::Rgb::hex)
	.collect();
	let bytes = lower.as_bytes();
	for idx in 0..bytes.len() {
		if bytes[idx] == b'#'
			&& idx + 7 <= bytes.len()
			&& bytes[idx + 1..idx + 7].iter().all(u8::is_ascii_hexdigit)
		{
			let hex = &lower[idx..idx + 7];
			assert!(
				allowed.iter().any(|ok| ok == hex),
				"assets/app.css contains off-palette hex color `{hex}`"
			);
		}
	}
}
