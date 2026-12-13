//! Home: the bound reaper on its stage before its lamp, who it is and how
//! far it has come, what it has taken and what is loose, and one way out
//! into the hunt (the art bible, §9, `ui-sanctum.png`).
//!
//! The ledger sits below the stage or beside it when there is room. Both
//! scroll together while the primary and the tab bar stay within reach.

use leptoskit::prelude::*;
use reapers_rules::PlayerState;
use reapers_rules::Progression;
use reapers_rules::Sighting;
use reapers_rules::Timestamp;

use super::home::spread;
use super::home::wide;
use super::open;
use crate::backend::KeeperKind;
use crate::l10n::Messages as _;
use crate::lookups::class_name;
use crate::lookups::light_name;
use crate::platform;
use crate::routes::Hunt;
use crate::routes::Route;
use crate::seams::HuskPortraitProps;
use crate::seams::ReaperStageProps;
use crate::seams::husk_portrait;
use crate::seams::reaper_hero;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::Rgb;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::roman_numeral;
use crate::theme::seed_for;
use crate::theme::sol_amount;
use crate::theme::space;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::fitted_title;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::kit::Primary;
use crate::ui::kit::Row;
use crate::ui::kit::Slip;
use crate::ui::kit::TALLY_GATE;
use crate::ui::kit::TabIcon;
use crate::ui::kit::app_tabs;
use crate::ui::kit::class_mark;
use crate::ui::kit::divider;
use crate::ui::kit::lamp;
use crate::ui::kit::measure;
use crate::ui::kit::stage_floor;
use crate::ui::kit::stamp;
use crate::ui::kit::tally;
use crate::ui::label;
use crate::ui::light;

/// The stage's share of a tall phone (`>= 820 pt` high): keeps the stage
/// well over 340 points (`~388 pt` on 844) while giving the loose section
/// breathing room above the primary.
const STAGE_HEIGHT_TALL: &str = "h-[46vh]";

/// The stage's share on a compact portrait phone (`< 820 pt` high, such as
/// 360×780): gives the reaper `~343 pt` while keeping `"Nothing is loose"`
/// and the `+` slot cleanly above the fold.
const STAGE_HEIGHT_COMPACT: &str = "h-[44vh]";

/// The stage's share when husks are loose: yields a sliver of height (`~372 pt`
/// on 866) so all three loose ghosts and their three-line sentence stay whole
/// above the primary button.
const STAGE_HEIGHT_CROWDED: &str = "h-[43vh]";

/// A husk ghost's side (48 pt on the 4 pt grid, ≥ 44 pt touch target).
const GHOST: u32 = 48;

/// The sanctum for `player`.
pub fn page(player: &PlayerState) -> Element {
	let game = Game::get();
	game.play(crate::sound::Score::Sanctum);
	let light = light();
	// The page follows the clock only while a husk is still surfacing.
	let untracked_now = game.now.get_untracked();
	let now = if player
		.sightings()
		.iter()
		.any(|sighting| !sighting.has_surfaced(untracked_now))
	{
		game.now.get()
	} else {
		untracked_now
	};
	let Some(weapon) = player.weapon() else {
		return View();
	};

	let (vw, vh) = platform::viewport();
	// A short stage needs only 240 pt beside the full-width ledger. Keep
	// the reaper at the top, level with the name, even on a long ledger.
	let short_row = !wide() && vh < 560.0 && vw >= f64::from(space::COLUMN_OUTER + 240);
	let crowded = !player.sightings().is_empty();
	let stage_class = if short_row {
		"relative flex-1 min-w-0 self-start h-[180px] overflow-hidden".to_owned()
	} else if wide() {
		"relative flex-1 min-w-0 h-[64vh] max-h-[560px] overflow-hidden".to_owned()
	} else if vh < 560.0 {
		"relative w-full h-[180px] min-h-[180px] shrink-0 overflow-hidden".to_owned()
	} else if crowded {
		format!("relative w-full {STAGE_HEIGHT_CROWDED} min-h-[220px] shrink-0 overflow-hidden")
	} else if vh >= 820.0 {
		format!("relative w-full {STAGE_HEIGHT_TALL} min-h-[240px] shrink-0 overflow-hidden")
	} else {
		format!("relative w-full {STAGE_HEIGHT_COMPACT} min-h-[220px] shrink-0 overflow-hidden")
	};

	let stage = View()
		.class(stage_class)
		.child(lamp_behind(player, light))
		.child(stage_floor(seed_for("sanctum-floor")))
		.child(reaper_hero(&ReaperStageProps::new(
			player.genome(),
			weapon,
			player.outfit(),
		)))
		.child(balance(player));

	let column = View()
		.class(format!(
			"w-full max-w-[{}px] self-center shrink-0 px-[{}px] pt-1 pb-4",
			space::COLUMN_OUTER,
			space::MARGIN
		))
		.child(identity(player, light))
		.child(View().class("w-full py-2").child(divider(7301)))
		.child(taken(player, light))
		.child(loose(player, now))
		.child(elsewhere(player));

	let content = if short_row {
		View().class("w-full flex-row").child(stage).child(column)
	} else {
		spread(stage, column)
	};

	// Keep the 3D stage inside one stable ScrollView across portrait and
	// landscape so rotating the viewport never unmounts the WebGL2 canvas.
	let mut screen = View()
		.class(format!(
			"relative flex-1 min-h-screen w-full {}",
			class::VIGIL_BG
		))
		.test_id("sanctum")
		.child(
			ScrollView()
				.class("flex-1 min-h-0 w-full")
				// The page opens at its top. The browser can hand this view the
				// scroll the screen before it left (the oath, scrolled to its
				// last button at a large text size); the offset is set once, so
				// the player's own scrolling is left alone after.
				.scroll_offset(leptoskit::native::ScrollOffset::new(0.0, 0.0))
				.test_id("sanctum-menu")
				.child(content),
		);

	screen = screen
		.child(
			View()
				.class(format!(
					"w-full max-w-[{}px] self-center shrink-0 px-[{}px] pt-2 pb-3",
					space::COLUMN_OUTER,
					space::MARGIN
				))
				.child(go_hunting(player, now, light)),
		)
		.child(
			View()
				.class("w-full shrink-0")
				.child(app_tabs(TabIcon::Lamp, light)),
		);

	if let Some(sighted) = game.sighted.get()
		&& player
			.sightings()
			.iter()
			.any(|loose| loose.id == sighted.id)
	{
		let top_offset = if game.slip.get().is_some() {
			"pt-safe-offset-24"
		} else {
			"pt-safe-offset-14"
		};
		screen = screen.child(
			View()
				.class(format!(
					"absolute left-0 right-0 top-0 items-center px-[{}px] {top_offset}",
					space::MARGIN
				))
				.child(sighted_slip(&sighted)),
		);
	}
	screen
}

/// The lamp disc behind the reaper, a little right of the stage's centre
/// and a little above it, as the board sets it (centre 204, 224 of a
/// 390-point phone). Waxing with the experience to the next level.
fn lamp_behind(player: &PlayerState, light: Rgb) -> Element {
	let (width, height) = platform::viewport();
	let stage_height = if wide() {
		height as f32 * 0.64
	} else if height >= 820.0 {
		height as f32 * 0.46
	} else if height >= 560.0 {
		height as f32 * 0.44
	} else {
		200.0
	};
	let radius = space::LAMP_RADIUS
		.min(stage_height * 0.286)
		.min(width as f32 * 0.34);
	View()
		.class("absolute inset-0 items-center justify-center pl-4 pb-4")
		.enabled(false)
		.aria_hidden(true)
		.child(lamp(
			radius.round(),
			Progression::level_progress(player.xp()),
			light,
			seed_for("sanctum-lamp"),
		))
}

/// The stage's top right corner: the SOL balance in Figures s3 (§9), backed
/// by an opaque vigil chip so contrast holds even if the reaper turns past
/// the corner, and non-interactive so dragging still turns the reaper.
fn balance(player: &PlayerState) -> Element {
	let words = crate::app::messages();
	let balance = sol_amount(player.lamports());
	let balance = if Game::get().keeper_kind.get() == Some(KeeperKind::Simnet) {
		words.simnet_balance(&balance)
	} else {
		words.common_sol(&balance)
	};
	View()
		.enabled(false)
		.class(format!(
			"absolute right-0 top-0 pr-[{}px] pt-safe-offset-4",
			space::MARGIN
		))
		.child(
			View()
				.class(format!("px-2 py-1 {}", class::VIGIL_BG))
				.child(figure(balance, Step::S3.size(), PAPER)),
		)
}

/// Who the reaper is: its class mark and class with its spot light name, its
/// name in fitted `<h1>` Display beside its level stamp, and how far its lamp
/// has waxed.
fn identity(player: &PlayerState, light: Rgb) -> Element {
	const STAMP: f32 = 72.0;
	let words = crate::app::messages();
	let genome = player.genome();
	let level = player.level();
	let name_room = measure() - STAMP - space::S3 as f32;
	let calling_line = words.roster_light(
		class_name(words, genome.reaper_class),
		light_name(words, genome.reaper_class),
	);
	let lamp_line = if level >= Progression::LEVEL_CAP {
		words.sanctum_lamp_full(&roman_numeral(level))
	} else {
		let earned = player.xp() - Progression::xp_for_level(level);
		words.sanctum_lamp_waxing(
			earned,
			Progression::xp_to_next(level),
			&roman_numeral(level + 1),
		)
	};
	View()
		.class("w-full gap-2")
		.child(
			View()
				.class(format!(
					"w-full flex-row items-center gap-[{}px]",
					space::S3
				))
				.child(
					View()
						.class("flex-1 min-w-0 gap-1")
						.child(
							View()
								.class("flex-row items-center gap-2")
								.child(class_mark(light, seed_for("sanctum-class")))
								.child(label(&calling_line, Step::S2.size(), PAPER)),
						)
						.child(
							fitted_title(genome.name(), name_room, Step::S7, PAPER)
								.test_id("sanctum-name"),
						),
				)
				.child(stamp(
					&roman_numeral(level),
					light,
					seed_for("sanctum-stamp"),
				)),
		)
		.child(figure(lamp_line, Step::S2.size(), ASH))
}

/// What the reaper has taken: the tally in gates of five, as many as the
/// line holds using [`TALLY_GATE`] so the newest spot stroke never clips,
/// and the whole count beside it.
fn taken(player: &PlayerState, light: Rgb) -> Element {
	/// The word "Taken", the count and the gaps between them.
	const BESIDE: f32 = 120.0;
	let words = crate::app::messages();
	let count = player.codex().len();
	let gates = ((measure() - BESIDE) / TALLY_GATE).floor().max(1.0) as u32;
	View()
		.class("w-full flex-row items-center gap-4 min-h-[28px]")
		.test_id("sanctum-taken")
		.child(label(words.sanctum_taken(), Step::S2.size(), ASH))
		.child(
			View()
				.class("flex-1 overflow-hidden")
				.aria_hidden(true)
				.child(tally(
					u32::try_from(count).unwrap_or(u32::MAX),
					gates,
					light,
					seed_for("sanctum-tally"),
				)),
		)
		.child(figure(count.to_string(), Step::S4.size(), PAPER))
}

/// What is loose in the veil: up to three husk ghosts, a sentence naming
/// them, and a dashed ring for the next empty place.
fn loose(player: &PlayerState, now: Timestamp) -> Element {
	let words = crate::app::messages();
	let sightings = player.sightings();
	let names: Vec<String> = sightings
		.iter()
		.map(|sighting| sighting.nft.title())
		.collect();
	let sentence = match names.as_slice() {
		[] => words.sanctum_nothing_loose().to_owned(),
		[first] => words.sanctum_loose_one(first),
		[first, second] => words.sanctum_loose_two(first, second),
		[first, second, third, ..] => words.sanctum_loose_three(first, second, third),
	};
	// One name fits beside its ghost. Several are set under theirs, at the
	// page's full width, where they take the fewest lines — and the ghosts
	// and empty slot stay grouped cleanly without a stray gap between them.
	let crowded = sightings.len() > 1;
	let sentence = body(sentence, Step::S3.size(), PAPER);
	let mut row = View().class("w-full flex-row items-center gap-3 pt-1");
	for sighting in sightings {
		row = row.child(ghost(sighting, now));
	}
	if crowded {
		if sightings.len() < PlayerState::MAX_SIGHTINGS {
			row = row.child(empty_place());
		}
	} else {
		row = row.child(View().class("flex-1 min-w-0").child(sentence.clone()));
		if sightings.len() < PlayerState::MAX_SIGHTINGS {
			row = row.child(empty_place());
		}
	}
	let mut section = View()
		.class("w-full pt-3")
		.child(
			View()
				.class("w-full flex-row items-center gap-3")
				.child(label(words.sanctum_loose(), Step::S2.size(), ASH))
				.child(
					View()
						.class("flex-1 h-[4px] overflow-hidden")
						.aria_hidden(true)
						.child(divider(7302)),
				)
				.child(figure(
					format!("{} / {}", sightings.len(), PlayerState::MAX_SIGHTINGS),
					Step::S3.size(),
					PAPER,
				)),
		)
		.child(row);
	if crowded {
		section = section.child(View().class("w-full pt-2").child(sentence));
	}
	section
}

/// One husk loose in the veil, as its portrait at 48 points: sighted, a
/// press hunts it; still surfacing, it says how long it has left.
fn ghost(sighting: &Sighting, now: Timestamp) -> Element {
	let words = crate::app::messages();
	let id = sighting.id;
	let title = sighting.nft.title();
	let portrait = View()
		.aria_hidden(true)
		.child(husk_portrait(HuskPortraitProps {
			nft: sighting.nft,
			size: GHOST,
			spent: false,
		}));
	let ghost = Pressable(title.clone())
		.class(format!(
			"relative shrink-0 w-[{GHOST}px] h-[{GHOST}px] active:opacity-75"
		))
		.test_id(format!("sanctum-sighting-{id}"))
		.child(portrait);
	if sighting.has_surfaced(now) {
		return ghost.on_press(move || {
			platform::tap();
			open(Hunt { sighting: id });
		});
	}
	let wait = sighting.surfaces_at.micros_since(now) / 1_000_000 + 1;
	ghost
		.accessibility_label(format!("{title}, {}", words.sanctum_surfacing(wait)))
		.enabled(false)
		.child(
			View()
				.class(format!(
					"absolute left-0 right-0 bottom-0 items-center bg-[{}]",
					KEY.hex_alpha(0.86)
				))
				.aria_hidden(true)
				.child(figure(
					words.sanctum_surfacing_soon(wait),
					Step::S1.size(),
					PAPER,
				)),
		)
}

/// The next empty place in the veil: a dashed ash ring with a plus. A press
/// opens the vault, where an NFT is released to fill it.
fn empty_place() -> Element {
	let words = crate::app::messages();
	let side = GHOST as f32;
	let centre = side / 2.0;
	let seed = seed_for("sanctum-empty-place");
	let ring = Plate::new(side, side)
		.dashed(
			&Recipe::once(Mark::circle(centre, centre, 16.0), seed),
			ASH,
			1.4,
			3.5,
			3.0,
		)
		.stroke(
			&Recipe::once(
				Mark::line(centre - 7.0, centre, centre + 7.0, centre),
				seed.wrapping_add(1),
			),
			ASH,
			1.4,
		)
		.stroke(
			&Recipe::once(
				Mark::line(centre, centre - 7.0, centre, centre + 7.0),
				seed.wrapping_add(2),
			),
			ASH,
			1.4,
		);
	Pressable(words.sanctum_loose_slot())
		.class(format!(
			"relative shrink-0 w-[{GHOST}px] h-[{GHOST}px] active:bg-[#ece3cf]/15"
		))
		.test_id("sanctum-release")
		.on_press(|| {
			platform::tap();
			open(Route::Vault);
		})
		.child(ring.over())
}

/// The primary (§9): "Go hunting", with how many husks are sighted nearby.
/// It hunts the first of them. With none sighted it sends the reaper after
/// a stray, so the one way out of the sanctum is never shut.
fn go_hunting(player: &PlayerState, now: Timestamp, light: Rgb) -> Element {
	let words = crate::app::messages();
	let sighted: Vec<_> = player
		.sightings()
		.iter()
		.filter(|sighting| sighting.has_surfaced(now))
		.map(|sighting| sighting.id)
		.collect();
	let primary = Primary::new(words.sanctum_go_hunting(), light).test_id("sanctum-hunt");
	match sighted.first().copied() {
		Some(first) => {
			primary
				.detail(words.sanctum_nearby(sighted.len() as i64))
				.on_press(move || open(Hunt { sighting: first }))
		}
		None => {
			primary
				.detail(words.sanctum_practice_detail())
				.on_press(|| open(Route::Practice))
		}
	}
}

/// The rest of what can be done from here, as rows under the page's fold:
/// the studio, the roster (a figure of one reaper or many), a practice hunt,
/// the colophon, and the simnet ledger in a simnet build. The board leaves
/// no room for them above the primary, and the tab bar carries the five
/// places.
fn elsewhere(player: &PlayerState) -> Element {
	let game = Game::get();
	let words = crate::app::messages();
	let mut rows = View()
		.class("w-full pt-4")
		.child(
			Row::new(words.sanctum_studio())
				.status(words.sanctum_studio_detail())
				.test_id("sanctum-studio")
				.on_press(|| open(Route::Studio)),
		)
		.child(
			Row::new(words.roster_title())
				.figure(words.sanctum_roster(player.reapers().len() as i64))
				.test_id("sanctum-roster")
				.on_press(|| open(Route::Roster)),
		)
		.child(
			Row::new(words.sanctum_practice())
				.status(words.sanctum_practice_detail())
				.test_id("sanctum-practice")
				.on_press(|| open(Route::Practice)),
		)
		.child(
			Row::new(words.sanctum_colophon())
				.status(words.sanctum_colophon_detail())
				.test_id("sanctum-colophon")
				.on_press(|| open(Route::Colophon)),
		);
	if game.keeper_kind.get() == Some(KeeperKind::Simnet) {
		let count = game.ledger.get().len() as i64;
		rows = rows.child(
			Row::new(words.sanctum_simnet())
				.figure(words.sanctum_simnet_detail(count))
				.test_id("sanctum-simnet")
				.on_press(|| open(Route::Simnet)),
		);
	}
	rows
}

/// "Husk sighted": the slip that drops in when a released husk surfaces. A
/// press hunts it.
fn sighted_slip(sighting: &Sighting) -> Element {
	let words = crate::app::messages();
	let id = sighting.id;
	Slip::new(words.sanctum_sighted_banner(&sighting.nft.title()))
		.test_id("sanctum-sighted-banner")
		.on_press(move || open(Hunt { sighting: id }))
		.aria_live(leptoskit::native::Live::Polite)
}
