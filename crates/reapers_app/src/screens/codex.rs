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
use crate::l10n::use_l10n;
use crate::lookups::feeding_name;
use crate::lookups::gift_name;
use crate::lookups::grade_name;
use crate::lookups::rarity_name;
use crate::lookups::temperament_name;
use crate::routes::Route;
use crate::seams::HuskPortraitProps;
use crate::seams::husk_portrait;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::seed_for;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::fitted_title;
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
	let words = use_l10n();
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

fn codex_page(player: &PlayerState) -> Element {
	let game = Game::get();
	let words = use_l10n();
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

	if let Some(reaper) = player.active_reaper() {
		let open = soul_open();
		let expanded = open.get();
		let soul = reaper.soul();
		let rank = SoulRules::rank(reaper.level(), reaper.memory(), soul.gift);
		let mut soul_block = View().class("w-full").child(
			Row::new(words.soul_title())
				.status(words.soul_birth_link(
					gift_name(&*words, soul.gift),
					temperament_name(&*words, soul.temperament),
				))
				.figure(words.soul_rank(rank, SoulRules::MAX_RANK))
				.disclosure(expanded)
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
		entries.push(
			View()
				.class("w-full pt-4 gap-4")
				.child(aside(words.codex_empty()))
				.child(Secondary::new(words.codex_go_vault()).on_press(|| open(Route::Vault))),
		);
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
			let mut title_col = View()
				.class("flex-1 min-w-0 gap-1")
				.child(body(entry.nft.title(), Step::S4.size(), PAPER))
				.child(
					View()
						.class("flex-row items-center gap-2")
						.child(pips(rarity_pips(rarity), seed))
						.child(label(rarity_name(&*words, rarity), Step::S1.size(), ASH)),
				);
			if is_unburned {
				title_col = title_col.child(wound_words(
					label(words.codex_unburned(), Step::S1.size(), PAPER),
					Step::S1.size(),
				));
			}
			let feeding_row = if entry.feeding == Feeding::Feast {
				View()
					.class("flex-row items-center gap-1")
					.child(View().aria_hidden(true).child(status_dot(true, spot, seed)))
					.child(label(
						feeding_name(&*words, entry.feeding),
						Step::S1.size(),
						PAPER,
					))
			} else {
				label(feeding_name(&*words, entry.feeding), Step::S1.size(), ASH)
			};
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
							.class("items-end gap-1 shrink-0")
							.child(label(
								grade_name(&*words, entry.grade),
								Step::S1.size(),
								ASH,
							))
							.child(feeding_row),
					)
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
