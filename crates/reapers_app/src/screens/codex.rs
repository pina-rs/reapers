//! The record of everything this reaper has absorbed, collection by
//! collection, and how far each set is from complete — on the vigil page
//! with the persistent tab bar.
//!
//! On a cluster build, a husk absorbed whose burn did not land is still in
//! the program's escrow: its entry offers to finish the burn.

use leptoskit::prelude::*;
use reapers_rules::Absorption;
use reapers_rules::Feeding;
use reapers_rules::Nft;
use reapers_rules::NftCollection;
use reapers_rules::PlayerState;
use reapers_rules::Rarity;
use reapers_rules::SoulRules;

use super::open;
use super::soul::soul_ledger;
use super::with_player;
use crate::chain::HuskPlace;
use crate::chain::WalletHusk;
use crate::l10n::Messages as _;
use crate::lookups::feeding_name;
use crate::lookups::gift_name;
use crate::lookups::grade_name;
use crate::lookups::rarity_name;
use crate::lookups::temperament_name;
use crate::platform;
use crate::routes::Route;
use crate::seams::HuskPortraitProps;
use crate::seams::husk_portrait;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Rgb;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::seed_for;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::fitted_title;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::kit::Row;
use crate::ui::kit::Secondary;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::StatRow;
use crate::ui::kit::State;
use crate::ui::kit::Surface;
use crate::ui::kit::TALLY_GATE;
use crate::ui::kit::TabIcon;
use crate::ui::kit::app_tabs;
use crate::ui::kit::divider;
use crate::ui::kit::measure;
use crate::ui::kit::pips;
use crate::ui::kit::status_dot;
use crate::ui::kit::tally;
use crate::ui::label;
use crate::ui::light;
use crate::ui::wound_words;

/// Whether the soul's ledger is open.
fn soul_open() -> RwSignal<bool> {
	thread_local! {
		static OPEN: RwSignal<bool> = crate::ui::lasting(|| RwSignal::new(false));
	}
	OPEN.with(|open| *open)
}

const fn rarity_pips(rarity: Rarity) -> u8 {
	match rarity {
		Rarity::Common => 1,
		Rarity::Uncommon => 2,
		Rarity::Rare => 3,
		Rarity::Epic => 4,
	}
}

/// Whether `entry` was absorbed and signed but its husk is still in the
/// program's escrow, as `husks`, the linked wallet's, have it: its burn did
/// not land.
pub fn unburned(husks: &[WalletHusk], entry: &Absorption) -> bool {
	entry.signature.is_some()
		&& husks
			.iter()
			.any(|husk| husk.nft == entry.nft && husk.place == HuskPlace::Escrowed)
}

/// Why `nft` is still in escrow, and the button that has the wallet burn
/// it with the receipt it was reaped with, styled for `surface`.
pub fn finish_burn_on(game: Game, nft: Nft, surface: Surface) -> Element {
	let words = crate::app::messages();
	let busy = game.busy.get();
	let button = Secondary::new(words.codex_finish_burn())
		.surface(surface)
		.destructive()
		.test_id(format!("codex-finish-burn-{}", nft.id()));
	let note = match surface {
		Surface::Vigil => aside(words.codex_finish_burn_note()),
		Surface::Paper => body(words.codex_finish_burn_note(), Step::S3.size(), RAISED),
	};
	View().class("w-full gap-3").child(note).child(if busy {
		button.state(State::Busy).print()
	} else {
		button.on_press(move || {
			game.attempt(
				move |keeper| async move { keeper.finish_burn(nft).await },
				move |done| {
					if done.is_none() {
						game.refresh_husks();
					}
				},
			);
		})
	})
}

/// The codex.
pub fn page() -> Element {
	with_player(codex_page)
}

/// The book on the tab, opened under the bound reaper's registration mark.
/// Keep one plate at every size so resizing never draws another set of paths.
fn blank_book(spot: Rgb) -> Element {
	let seed = seed_for("codex-blank-book");
	let disc = Mark::waxing(120.0 + space::REGISTER, 68.0 + space::REGISTER, 34.0, 1.0);
	let mut plate = Plate::new(240.0, 192.0)
		.fill(&Recipe::once(Mark::halftone(120.0, 76.0, 64.0), seed), spot)
		.fill(&Recipe::once(disc, seed), spot)
		.stroke(
			&Recipe::twice(Mark::circle(120.0, 68.0, 34.0), seed),
			KEY,
			stroke::STAMP,
		);
	for mark in [
		Mark::circle(120.0, 68.0, 14.0),
		Mark::line(98.0, 68.0, 142.0, 68.0),
		Mark::line(120.0, 46.0, 120.0, 90.0),
	] {
		plate = plate.stroke(&Recipe::once(mark, seed), KEY, stroke::EMPHASIS);
	}

	// Two blank leaves, with the fore edges hatched beneath them.
	for side in [-1.0_f32, 1.0] {
		let point = |x: f32, y: f32| (120.0 + side * x, y);
		for ray in [
			[point(56.0, 28.0), point(67.0, 16.0)],
			[point(69.0, 48.0), point(93.0, 38.0)],
			[point(76.0, 72.0), point(88.0, 72.0)],
		] {
			plate = plate.stroke(
				&Recipe::once(Mark::path(&ray, false), seed),
				PAPER,
				stroke::MARK,
			);
		}
		let leaf = [
			point(0.0, 124.0),
			point(34.0, 103.0),
			point(62.0, 96.0),
			point(86.0, 96.0),
			point(106.0, 149.0),
			point(66.0, 150.0),
			point(32.0, 157.0),
			point(0.0, 174.0),
		];
		let edge = [
			leaf[4],
			leaf[5],
			leaf[6],
			leaf[7],
			point(0.0, 182.0),
			point(44.0, 168.0),
			point(110.0, 162.0),
		];
		plate = plate
			.shape(&edge, PAPER)
			.stroke(
				&Recipe::once(Mark::hatch(&edge, 4.0, 60), seed),
				KEY,
				stroke::LINK,
			)
			.stroke(
				&Recipe::twice(Mark::path(&edge, true), seed),
				KEY,
				stroke::CARD,
			)
			.shape(&leaf, PAPER)
			.shape(&[leaf[0], point(8.0, 169.0), leaf[7]], KEY)
			.stroke(
				&Recipe::twice(Mark::path(&leaf, true), seed),
				KEY,
				stroke::STAMP,
			);
	}
	plate.over()
}

fn empty_record(spot: Rgb, expanded: bool) -> Element {
	let words = use_l10n();
	let (_, height) = platform::viewport();
	let message = if expanded || height < 552.0 {
		View()
			.class("w-full pt-4 gap-4")
			.child(aside(words.codex_empty()))
	} else {
		// Reserve the title, soul row, vault action and tabs. Each 20 × 16
		// step keeps the book's 5:4 aspect ratio on the four-point grid.
		let units = ((height as u32).saturating_sub(520) / 16)
			.clamp(4, 16)
			.min(measure() as u32 / 20);
		let (spacing, caption) = if height >= 752.0 {
			(
				"pt-8 gap-6",
				body(words.codex_empty(), Step::S4.size(), PAPER),
			)
		} else {
			("pt-1 gap-3", aside(words.codex_empty()))
		};
		View()
			.class(format!("w-full {spacing}"))
			.child(
				View()
					.class(format!(
						"relative self-center w-[{}px] h-[{}px]",
						units * 20,
						units * 16
					))
					.aria_hidden(true)
					.child(blank_book(spot)),
			)
			.child(caption)
	};
	message.child(Secondary::new(words.codex_go_vault()).on_press(|| open(Route::Vault)))
}

fn codex_page(player: &PlayerState) -> Element {
	let game = Game::get();
	let words = crate::app::messages();
	let spot = light();
	let husks = game.wallet_husks.get();
	let mut entries = Vec::new();

	// Tally of the taken across the top of the codex.
	let taken_count = player.codex().len();
	let gates = ((measure() - 120.0) / TALLY_GATE).floor().max(1.0) as u32;
	entries.push(
		View()
			.class("w-full flex-row items-center gap-4 min-h-[28px] py-1")
			.child(label(words.sanctum_taken(), Step::S2.size(), ASH))
			.child(
				View()
					.class("flex-1 overflow-hidden")
					.aria_hidden(true)
					.child(tally(
						u32::try_from(taken_count).unwrap_or(u32::MAX),
						gates,
						spot,
						seed_for("codex-tally"),
					)),
			)
			.child(figure(taken_count.to_string(), Step::S4.size(), PAPER)),
	);

	let open = soul_open();
	let expanded = open.get();
	if let Some(reaper) = player.active_reaper() {
		let soul = reaper.soul();
		let rank = SoulRules::rank(reaper.level(), reaper.memory(), soul.gift);
		let birth = words.soul_birth_link(
			gift_name(&*words, soul.gift),
			temperament_name(&*words, soul.temperament),
		);
		let rank = words.soul_rank(rank, SoulRules::MAX_RANK);
		let row = Row::new(words.soul_title());
		let row = if measure() < 360.0 {
			row.status(format!("{birth}\n{rank}"))
		} else {
			row.status(birth).figure(rank)
		};
		let mut soul_block = View().class("w-full").child(
			row.disclosure(expanded)
				.test_id("codex-soul")
				.on_press(move || open.update(|open| *open = !*open)),
		);
		if expanded {
			soul_block = soul_block.child(View().class("w-full pt-2 pb-3").child(soul_ledger(
				reaper.genome(),
				reaper.level(),
				reaper.memory(),
			)));
		}
		entries.push(soul_block);
	}

	if player.codex().is_empty() {
		entries.push(empty_record(spot, expanded));
	}

	for collection in NftCollection::ALL {
		let absorbed = player.absorbed_from(collection);
		if absorbed == 0 {
			continue;
		}
		let complete = absorbed >= NftCollection::SET_SIZE;
		let col_seed = seed_for(collection.title());
		entries.push(
			View().class("w-full pt-4").child(
				SectionHeading::new(collection.title())
					.detail(words.codex_set(absorbed as i64, collection.rarities().len() as i64))
					.view(),
			),
		);
		let progress_row = if complete {
			View()
				.class("w-full flex-row items-center gap-2 pb-1")
				.child(
					View()
						.aria_hidden(true)
						.child(status_dot(true, spot, col_seed)),
				)
				.child(body(words.codex_set_complete(), Step::S3.size(), PAPER))
		} else {
			aside(words.codex_set_progress((NftCollection::SET_SIZE - absorbed) as i64))
		};
		entries.push(progress_row);
		for entry in player
			.codex()
			.iter()
			.filter(|entry| entry.nft.collection == collection)
		{
			let is_unburned = unburned(&husks, entry);
			let seed = seed_for(&entry.nft.id());
			let rarity = entry.nft.rarity();
			let feeding_row = if entry.feeding == Feeding::Feast {
				View()
					.class("flex-row items-center gap-1")
					.child(View().aria_hidden(true).child(status_dot(true, spot, seed)))
					.child(label(
						feeding_name(words, entry.feeding),
						Step::S1.size(),
						PAPER,
					))
			} else {
				label(feeding_name(words, entry.feeding), Step::S1.size(), ASH)
			};
			let mut title_col = View()
				.class("flex-1 min-w-0 gap-1")
				.child(body(entry.nft.title(), Step::S4.size(), PAPER))
				.child(
					View()
						.class(
							"w-full flex-row flex-wrap items-center justify-between gap-x-3 gap-y-1",
						)
						.child(
							View()
								.class("flex-row items-center gap-2")
								.child(pips(rarity_pips(rarity), seed))
								.child(label(rarity_name(words, rarity), Step::S1.size(), ASH)),
						)
						.child(label(
							grade_name(words, entry.grade),
							Step::S1.size(),
							ASH,
						))
						.child(feeding_row),
				);
			if is_unburned {
				title_col = title_col.child(wound_words(
					label(words.codex_unburned(), Step::S1.size(), PAPER),
					Step::S1.size(),
				));
			}
			entries.push(
				View()
					.class("relative w-full flex-row items-center gap-3 py-2")
					.child(
						View()
							.aria_hidden(true)
							.child(husk_portrait(HuskPortraitProps {
								nft: entry.nft,
								size: 48,
								spent: false,
							})),
					)
					.child(title_col)
					.child(
						View()
							.class("absolute left-0 right-0 bottom-[-2px]")
							.child(divider(seed)),
					),
			);
			if is_unburned {
				entries.push(View().class("w-full py-2").child(finish_burn_on(
					game,
					entry.nft,
					Surface::Vigil,
				)));
			}
		}
	}

	if player.hunts_lost() > 0 {
		entries.push(
			View()
				.class("w-full pt-4")
				.child(StatRow::new(words.codex_lost(), player.hunts_lost().to_string()).view()),
		);
	}

	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.test_id("codex")
		.child(
			ScrollView().class("flex-1 w-full").child(
				View()
					.class(format!(
						"w-full max-w-[{}px] self-center px-[{}px] pt-safe-offset-4 pb-6 gap-3",
						space::COLUMN_OUTER,
						space::MARGIN
					))
					.child(label(words.codex_overline(), Step::S2.size(), ASH))
					.child(fitted_title(
						words.codex_title(),
						measure(),
						Step::S6,
						PAPER,
					))
					.children(entries),
			),
		)
		.child(
			View()
				.class("w-full shrink-0")
				.child(app_tabs(TabIcon::Book, spot)),
		)
}
