//! Where a player is bound to a reaper they did not choose.
//!
//! Three moments: the oath is read, the shuffle turns, and the reaper it
//! drew steps out before its lamp in its own class light for the first time.

use std::time::Duration;

use leptoskit::prelude::*;
use reapers_rules::Omen;
use reapers_rules::PlayerState;
use reapers_rules::REAPER_GIVEN_NAMES;

use super::home;
<<<<<<< HEAD
use super::home::spread;
use super::home::wide;
use crate::l10n::use_l10n;
=======
use crate::l10n::Messages as _;
>>>>>>> 068bcae (perf(wave2): devirtualize l10n, strip landing runtime, compact GLB models)
use crate::lookups::class_line;
use crate::lookups::class_name;
use crate::lookups::light_name;
use crate::lookups::omen_name;
use crate::lookups::perk_line;
use crate::lookups::perk_name;
use crate::lookups::weapon_name;
use crate::platform;
use crate::seams::ReaperStageProps;
use crate::seams::reaper_stage;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::SCRIM;
use crate::theme::Step;
use crate::theme::UNBOUND;
use crate::theme::class;
use crate::theme::light;
use crate::theme::seed_for;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::fitted_title;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::kit::BackButton;
use crate::ui::kit::Primary;
use crate::ui::kit::StatRow;
use crate::ui::kit::State;
use crate::ui::kit::Surface;
use crate::ui::kit::class_mark;
use crate::ui::kit::divider;
use crate::ui::kit::lamp;
use crate::ui::kit::measure;
use crate::ui::kit::rating_pips;
use crate::ui::kit::stage_floor;
use crate::ui::kit::stamp;
use crate::ui::kit::steady;
use crate::ui::label;
use crate::ui::status_body;

/// The shuffle turns for at least this long, however fast the keeper
/// answers, so the draw has weight.
const SUSPENSE: Duration = Duration::from_millis(1800);

/// Reduced-motion suspense: calm and brief without name strobing.
const STEADY_SUSPENSE: Duration = Duration::from_millis(400);

/// How often the shuffle prints another name (on twos × 2: 6 prints a
/// second, readable and well below flicker thresholds).
const SHUFFLE: Duration = Duration::from_millis(166);

/// What the oath screen is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
	Reading,
	/// The shuffle is turning, showing the name at this index.
	Turning(usize),
	Drawn,
}

/// Whether the oath shuffle is currently turning and back navigation should
/// be held until it settles.
pub fn is_turning() -> bool {
	matches!(moment_signal().get_untracked(), Moment::Turning(_))
}

/// The oath.
pub fn page() -> Element {
	let game = Game::get();
	let moment = moment_signal();
	// A bound player sees the reaper the shuffle drew whenever it is not
	// turning, as the Flutter oath did.
	match (moment.get(), game.player()) {
		(Moment::Turning(index), _) => reading(game, moment, Some(index)),
		(_, Some(player)) if player.oath_taken() => drawn(&player, game.slip.get().is_some()),
		_ => reading(game, moment, None),
	}
}

/// The screen's own state, kept for as long as the app runs: a player who
/// leaves mid-shuffle comes back to it.
fn moment_signal() -> RwSignal<Moment> {
	thread_local! {
		static MOMENT: RwSignal<Moment> = crate::ui::lasting(|| RwSignal::new(Moment::Reading));
	}
	MOMENT.with(|moment| *moment)
}

/// Speaks the oath: asks the keeper to draw a reaper, and turns the shuffle
/// for at least [`SUSPENSE`] meanwhile (without strobing under reduced motion).
fn speak(game: Game, moment: RwSignal<Moment>) {
	let reduced = steady();
	let suspense = if reduced { STEADY_SUSPENSE } else { SUSPENSE };
	moment.set(Moment::Turning(0));
	if !reduced {
		platform::spawn(async move {
			let mut index = 0;
			let mut turned = Duration::ZERO;
			while turned < suspense && matches!(moment.get_untracked(), Moment::Turning(_)) {
				if !platform::sleep(SHUFFLE).await {
					break;
				}
				turned += SHUFFLE;
				index = (index + 7) % REAPER_GIVEN_NAMES.len();
				// A refusal may have stopped the shuffle while it slept.
				if matches!(moment.get_untracked(), Moment::Turning(_)) {
					moment.set(Moment::Turning(index));
				}
			}
		});
	}
	game.change(
		|keeper| async move { keeper.take_oath().await },
		move |bound| {
			if bound {
				platform::spawn(async move {
					platform::sleep(suspense).await;
					platform::thud();
					moment.set(Moment::Drawn);
				});
			} else {
				moment.set(Moment::Reading);
			}
		},
	);
}

fn reading(game: Game, moment: RwSignal<Moment>, turning: Option<usize>) -> Element {
	let words = crate::app::messages();
	let reduced = steady();
	let mut top = View().class("w-full min-h-[44px]");
	if turning.is_none() {
		top = top.child(BackButton::new().back_or_home());
	}

	let body_section = match turning {
		Some(index) if !reduced => {
			View()
				.class("w-full gap-3")
				.child(label(words.oath_overline(), Step::S2.size(), ASH))
				.child(
					fitted_title(REAPER_GIVEN_NAMES[index], measure(), Step::S7, PAPER)
						.test_id("oath-shuffle"),
				)
		}
		Some(_) => {
			View()
				.class("w-full gap-3")
				.child(label(words.oath_overline(), Step::S2.size(), ASH))
				.child(
					status_body(words.oath_turning(), Step::S4.size(), PAPER)
						.test_id("oath-shuffle"),
				)
		}
		None => {
			View()
				.class("w-full gap-3")
				.child(label(words.oath_overline(), Step::S2.size(), ASH))
				.child(fitted_title(words.oath_title(), measure(), Step::S7, PAPER))
				.child(crate::ui::prose(words.oath_body()))
		}
	};

	let action = match turning {
		Some(_) => {
			Primary::new(words.oath_turning(), UNBOUND)
				.state(State::Busy)
				.test_id("oath-speak")
				.print()
		}
		None => {
			Primary::new(words.oath_speak(), UNBOUND)
				.test_id("oath-speak")
				.on_press(move || speak(game, moment))
		}
	};

	let ledger = View()
		.class(format!(
			"w-full max-w-[{}px] self-center shrink-0 px-[{}px] gap-6",
			space::COLUMN_OUTER,
			space::MARGIN
		))
		.child(body_section)
		.child(action);
	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.child(
			ScrollView().class("flex-1 w-full").child(
				View()
					.class("min-h-screen w-full pt-safe-offset-2 pb-safe-offset-4")
					.child(
						View()
							.class(format!(
								"w-full max-w-[{}px] self-center px-[{}px]",
								2 * space::COLUMN_OUTER,
								space::MARGIN
							))
							.child(top),
					)
					.child(
						View()
							.class("grow justify-center w-full")
							.child(spread(unborn_stage(turning.is_some()), ledger)),
					),
			),
		)
}

/// The unlit veil disc waiting on the stage floor before the oath ignites
/// the drawn reaper's class light in the same circle.
fn unborn_stage(turning: bool) -> Element {
	let seed = seed_for("oath-veil");
	let outer = Recipe::twice(Mark::circle(110.0, 110.0, 92.0), seed);
	let inner = Recipe::once(Mark::circle(110.0, 110.0, 74.0), seed.wrapping_add(2));
	let mut plate = Plate::new(220.0, 220.0).fill(
		&Recipe::once(Mark::waxing(110.0, 110.0, 88.0, 1.0), 0),
		SCRIM,
	);
	if turning {
		plate = plate
			.stroke(&outer, PAPER, stroke::PRIMARY)
			.stroke(&inner, ASH, stroke::SLIP);
	} else {
		plate = plate
			.dashed(&outer, ASH, stroke::SLIP, 7.0, 6.0)
			.stroke(&inner, KEY, stroke::CARD);
	}
	let compact = platform::viewport().1 < 680.0;
	let side = if compact { 144 } else { 220 };
	let layout = if wide() { "flex-1 min-w-0" } else { "w-full" };
	View()
		.class(format!(
			"relative {layout} items-center justify-center pb-6 mb-4 overflow-hidden"
		))
		.aria_hidden(true)
		.child(
			View()
				.class(format!(
					"relative w-[{side}px] h-[{side}px] items-center justify-center"
				))
				.child(plate.over())
				.child(
					View()
						.class("absolute inset-0 items-center justify-center")
						.child(crate::brand::reapers_mark(
							if compact { 52 } else { 76 },
							false,
						)),
				),
		)
		.child(stage_floor(seed.wrapping_add(7)))
}

/// The reaper the shuffle drew, stepping out before its lamp in its own
/// class light for the first time — no gradient scrim and no words overlaid
/// on the 3D stage.
#[allow(
	clippy::too_many_lines,
	reason = "one reveal ledger, read top to bottom"
)]
fn drawn(player: &PlayerState, showing_slip: bool) -> Element {
	let words = crate::app::messages();
	let genome = player.genome();
	let reaper_class = genome.reaper_class;
	let spot = light(reaper_class);
	let reduced = steady();
	let rise = |delay: u32, element: Element| {
		if reduced {
			element
		} else {
			element.class(format!(
				"starting:translate-y-[8px] transition-transform duration-[333ms] ease-out delay-[{delay}ms]"
			))
		}
	};
	let Some(weapon) = player.weapon() else {
		return View();
	};
	let stats = reaper_class.stats();
	let (vw, vh) = platform::viewport();
	let wide = wide();
	let compact = !wide && vh < 680.0;
	// Leave the same clearance as the sanctum's slip. Share the cost with
	// the stage on phones, keeping the canvas in place as the slip clears.
	let top = if showing_slip {
		"pt-safe-offset-24"
	} else {
		"pt-safe"
	};
	let stage_height = if wide {
		vh as f32 * 0.64
	} else if showing_slip {
		(vh as f32 * 0.36 - 48.0).max(144.0)
	} else if vh >= 560.0 {
		(vh as f32 * 0.36).max(200.0)
	} else {
		180.0
	};
	let lamp_radius = (stage_height * 0.28)
		.min(vw as f32 * 0.30)
		.min(space::LAMP_RADIUS)
		.round();
	let name_width = (measure() - 88.0).max(160.0);

	let ratings = View()
		.class(if compact { "w-full" } else { "w-full gap-1" })
		.child(rating_pips(
			words.sanctum_stat_strike(),
			stats.strike as u8,
			5,
			spot,
			Surface::Vigil,
			seed_for("oath-strike"),
		))
		.child(rating_pips(
			words.sanctum_stat_reach(),
			stats.reach as u8,
			5,
			spot,
			Surface::Vigil,
			seed_for("oath-reach"),
		))
		.child(rating_pips(
			words.sanctum_stat_capture(),
			stats.capture as u8,
			5,
			spot,
			Surface::Vigil,
			seed_for("oath-capture"),
		))
		.child(rating_pips(
			words.sanctum_stat_resilience(),
			stats.resilience as u8,
			5,
			spot,
			Surface::Vigil,
			seed_for("oath-resilience"),
		));
	let description = crate::ui::aside(class_line(words, reaper_class));
	// On short phones keep the four ratings together above the pinned
	// action, letting the description follow them in the scroll.
	let (above_divider, below_divider) = if compact {
		(ratings, description)
	} else {
		(description, ratings)
	};
	let mut details = View().class("w-full gap-1").child(below_divider).child(
		View()
			.class("w-full pt-2 gap-1")
			.child(
				StatRow::new(
					words.oath_weapon(),
					weapon_name(words, reaper_class.weapon()),
				)
				.view(),
			)
			.child(
				StatRow::new(words.oath_perk(), perk_name(words, reaper_class.perk()))
					.unruled()
					.view(),
			)
			.child(crate::ui::aside(perk_line(words, reaper_class.perk()))),
	);
	if genome.omen != Omen::None {
		details = details
			.child(
				View()
					.class("w-full pt-1")
					.child(divider(seed_for("oath-omen-rule"))),
			)
			.child(
				StatRow::new(words.oath_omen(), omen_name(words, genome.omen))
					.unruled()
					.view(),
			);
	}

	let calling_line = words.roster_light(
		class_name(words, reaper_class),
		light_name(words, reaper_class),
	);

	let stage_class = if wide {
		"relative flex-1 min-w-0 h-[64vh] max-h-[560px] overflow-hidden".to_owned()
	} else {
		format!("relative w-full h-[{stage_height:.0}px] shrink-0 overflow-hidden")
	};
	let stage = View()
		.class(stage_class)
		.child(
			View()
				.class("absolute inset-0 items-center justify-center")
				.aria_hidden(true)
				.child(lamp(lamp_radius, 0.0, spot, seed_for("oath-lamp"))),
		)
		.child(stage_floor(seed_for("oath-floor")))
		.child(reaper_stage(&ReaperStageProps {
			turns_on_its_own: true,
			..ReaperStageProps::new(genome, weapon, player.outfit())
		}));

	let gap = if compact { "gap-2" } else { "gap-3" };
	let sheet_body = View()
		.class(format!(
			"w-full max-w-[{}px] self-center shrink-0 px-[{}px] pt-2 pb-4 {gap}",
			space::COLUMN_OUTER,
			space::MARGIN
		))
		.child(rise(
			0,
			label(words.oath_drawn_overline(), Step::S2.size(), ASH),
		))
		.child(rise(
			83,
			View()
				.class("w-full flex-row items-center justify-between gap-3")
				.child(
					View()
						.class("flex-1 min-w-0 gap-1")
						.child(
							View()
								.class("flex-row items-center gap-2")
								.child(class_mark(spot, seed_for("oath-class")))
								.child(label(&calling_line, Step::S2.size(), PAPER)),
						)
						.child(
							fitted_title(genome.name(), name_width, Step::S7, PAPER)
								.test_id("oath-name"),
						),
				)
				.child(stamp(
					&crate::theme::roman_numeral(player.level()),
					spot,
					seed_for(&genome.name()),
				)),
		))
		.child(rise(166, above_divider))
		.child(divider(seed_for("oath-divider")))
		.child(rise(249, details));

	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.test_id("oath-drawn")
		.child(
			ScrollView()
				.class(format!("flex-1 min-h-[120px] w-full {top}"))
				.child(spread(stage, sheet_body)),
		)
		.child(
			View()
				.class(format!(
					"w-full max-w-[{}px] self-center shrink-0 px-[{}px] pt-2 pb-safe-offset-4",
					space::COLUMN_OUTER,
					space::MARGIN
				))
				.child(
					Primary::new(words.oath_enter(), spot)
						.test_id("oath-enter")
						.on_press(home),
				),
		)
}
