//! The vault and the market in one Second Ink ledger: every NFT of every
//! collection, filterable by All, Yours, or Market, with a deckled paper
//! sheet for inspecting, buying, releasing, or jumping straight into a
//! loose hunt.
//!
//! Buying here is a stand-in. See docs/nfts.md for what replaces it. On a
//! cluster build, a husk the linked wallet holds as a real demo Core asset
//! is released from the wallet instead: the wallet signs its escrow.

use leptoskit::prelude::*;
use reapers_rules::Nft;
use reapers_rules::NftCollection;
use reapers_rules::PlayerState;
use reapers_rules::Rarity;
use reapers_rules::market_listings;

use super::codex::finish_burn_on;
use super::codex::unburned;
use super::home;
use super::open;
use super::with_player;
use crate::backend::KeeperKind;
use crate::chain::HuskPlace;
use crate::chain::WalletHusk;
use crate::l10n::use_l10n;
use crate::lookups::cluster_name;
use crate::lookups::rarity_name;
use crate::platform;
use crate::routes::Hunt;
use crate::seams::HuskPortraitProps;
use crate::seams::husk_portrait;
use crate::state::Game;
use crate::state::Overlay;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Rgb;
use crate::theme::SCRIM;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::seed_for;
use crate::theme::short_address;
use crate::theme::sol_amount;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::fitted_display;
use crate::ui::fitted_title;
use crate::ui::kit::PaperSheet;
use crate::ui::kit::Primary;
use crate::ui::kit::Quiet;
use crate::ui::kit::Secondary;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::StatRow;
use crate::ui::kit::State;
use crate::ui::kit::SubTab;
use crate::ui::kit::Surface;
use crate::ui::kit::TabIcon;
use crate::ui::kit::app_tabs;
use crate::ui::kit::arrow;
use crate::ui::kit::divider;
use crate::ui::kit::measure;
use crate::ui::kit::pips;
use crate::ui::kit::pips_on;
use crate::ui::kit::status_dot;
use crate::ui::kit::sub_tabs;
use crate::ui::label;
use crate::ui::light;
use crate::ui::wound_words;

/// Which subset of the vault catalogue is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
	All,
	Yours,
	Market,
}

fn filter_signal() -> RwSignal<Filter> {
	thread_local! {
		static FILTER: RwSignal<Filter> = crate::ui::lasting(|| RwSignal::new(Filter::All));
	}
	FILTER.with(|filter| *filter)
}

/// How many rarity pips `rarity` carries (1 for common up to 4 for epic).
const fn rarity_pips(rarity: Rarity) -> u8 {
	match rarity {
		Rarity::Common => 1,
		Rarity::Uncommon => 2,
		Rarity::Rare => 3,
		Rarity::Epic => 4,
	}
}

/// Where an NFT stands with this player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holding {
	Listed,
	Held,
	Loose,
	Absorbed,
	/// A real demo husk the linked wallet holds, on a cluster build.
	InWallet,
	/// A real demo husk the wallet released into escrow, not yet loose.
	Escrowed,
	/// A real demo husk absorbed whose burn did not land: still in escrow.
	Unburned,
}

impl Holding {
	const fn is_yours(self) -> bool {
		matches!(
			self,
			Self::Held
				| Self::Loose
				| Self::Absorbed
				| Self::InWallet
				| Self::Escrowed
				| Self::Unburned
		)
	}
}

fn holding_of(player: &PlayerState, husks: &[WalletHusk], nft: Nft) -> Holding {
	let place = husks
		.iter()
		.find(|husk| husk.nft == nft)
		.map(|husk| husk.place);
	let loose = player
		.sightings()
		.iter()
		.any(|sighting| sighting.nft == nft);
	let absorbed = player.codex().iter().find(|entry| entry.nft == nft);
	match place {
		Some(HuskPlace::Escrowed) if absorbed.is_some_and(|entry| unburned(husks, entry)) => {
			return Holding::Unburned;
		}
		Some(HuskPlace::InWallet) => return Holding::InWallet,
		Some(HuskPlace::Escrowed) if !loose => return Holding::Escrowed,
		_ => {}
	}
	if player.vault().contains(&nft) {
		Holding::Held
	} else if loose {
		Holding::Loose
	} else if absorbed.is_some() {
		Holding::Absorbed
	} else {
		Holding::Listed
	}
}

/// The vault.
pub fn page() -> Element {
	with_player(vault_page)
}

#[allow(
	clippy::too_many_lines,
	reason = "one catalogue page, read top to bottom"
)]
fn vault_page(player: &PlayerState) -> Element {
	let game = Game::get();
	let words = use_l10n();
	let husks = game.wallet_husks.get();
	let spot = light();
	let listings = market_listings();
	let filter_sig = filter_signal();
	let filter = filter_sig.get();
	// Leave room for the portrait, four pips and a wallet status in each column.
	let (width, _) = platform::viewport();
	let paired = width >= f64::from(2 * (460 + space::MARGIN) + space::S7);
	let (outer, title_width, title_step) = if paired {
		let outer = 2 * space::COLUMN + space::S7 + 2 * space::MARGIN;
		let inner = (width as f32).min(outer as f32) - 2.0 * space::MARGIN as f32;
		(outer, inner, Step::S7)
	} else {
		(space::COLUMN_OUTER, measure(), Step::S6)
	};

	// Build O(1) lookup tables once per render instead of scanning vault,
	// sightings, codex, and wallet husks for every one of the 40 NFTs.
	let vault_set: std::collections::HashSet<Nft> = player.vault().iter().copied().collect();
	let loose_set: std::collections::HashSet<Nft> =
		player.sightings().iter().map(|s| s.nft).collect();
	let codex_map: std::collections::HashMap<Nft, &reapers_rules::Absorption> = player
		.codex()
		.iter()
		.map(|entry| (entry.nft, entry))
		.collect();
	let husk_map: std::collections::HashMap<Nft, HuskPlace> =
		husks.iter().map(|h| (h.nft, h.place)).collect();
	let mut absorbed_counts = [0_i64; NftCollection::ALL.len()];
	for entry in player.codex() {
		if let Some(idx) = NftCollection::ALL
			.iter()
			.position(|&c| c == entry.nft.collection)
		{
			absorbed_counts[idx] += 1;
		}
	}

	let mut entries = Vec::with_capacity(listings.len() + NftCollection::ALL.len() + 5);
	entries.push(aside(words.vault_stand_in_short()));
	if let Some(cluster) = game.cluster() {
		entries.push(aside(
			words.vault_cluster(cluster_name(&*words, cluster.name)),
		));
	}

	let mut matched_any = false;
	for (col_idx, collection) in NftCollection::ALL.iter().copied().enumerate() {
		let items: Vec<(Nft, Holding)> = listings
			.iter()
			.copied()
			.filter(|nft| nft.collection == collection)
			.map(|nft| {
				let holding =
					holding_fast(nft, &vault_set, &loose_set, &codex_map, &husk_map, &husks);
				(nft, holding)
			})
			.filter(|&(_, holding)| {
				match filter {
					Filter::All => true,
					Filter::Yours => holding.is_yours(),
					Filter::Market => holding == Holding::Listed,
				}
			})
			.collect();
		if items.is_empty() {
			continue;
		}
		matched_any = true;
		entries.push(
			View().class("w-full pt-4").child(
				SectionHeading::new(collection.title())
					.detail(words.vault_absorbed_count(
						absorbed_counts[col_idx],
						collection.rarities().len() as i64,
					))
					.view(),
			),
		);
		let mut rows = items
			.into_iter()
			.map(|(nft, holding)| nft_row(&*words, game, nft, holding, spot, paired));
		if paired {
			// Pair consecutive entries within this collection, preserving tab order.
			while let Some(left) = rows.next() {
				let right = rows
					.next()
					.unwrap_or_else(|| View().class("flex-1 min-w-0").aria_hidden(true));
				entries.push(
					View()
						.class("w-full flex-row items-stretch gap-8")
						.child(left)
						.child(right),
				);
			}
		} else {
			entries.extend(rows);
		}
	}
	if !matched_any {
		let (message, action_label, target_filter) = match filter {
			Filter::Market => {
				(
					words.vault_empty_market(),
					words.vault_filter_yours(),
					Filter::Yours,
				)
			}
			Filter::Yours | Filter::All => {
				(
					words.vault_empty_yours(),
					words.vault_filter_market(),
					Filter::Market,
				)
			}
		};
		entries.push(
			View()
				.class("w-full pt-4 gap-3")
				.child(aside(message))
				.child(Quiet::new(action_label).on_press(move || filter_sig.set(target_filter))),
		);
	}
	entries.push(
		View()
			.class("w-full pt-4")
			.child(aside(words.vault_stand_in())),
	);

	let filters = sub_tabs(
		vec![
			SubTab::new(
				words.vault_filter_all(),
				"vault-filter-all",
				filter == Filter::All,
				move || filter_sig.set(Filter::All),
			),
			SubTab::new(
				words.vault_filter_yours(),
				"vault-filter-yours",
				filter == Filter::Yours,
				move || filter_sig.set(Filter::Yours),
			),
			SubTab::new(
				words.vault_filter_market(),
				"vault-filter-market",
				filter == Filter::Market,
				move || filter_sig.set(Filter::Market),
			),
		],
		spot,
		Surface::Vigil,
		words.vault_overline(),
	);

	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.test_id("vault")
		.child(
			ScrollView().class("flex-1 w-full").child(
				View()
					.class(format!(
						"w-full max-w-[{outer}px] self-center px-[{}px] pt-safe-offset-4 pb-6 gap-3",
						space::MARGIN
					))
					.child(
						View()
							.class(
								"w-full flex-row flex-wrap items-center justify-between gap-x-3 gap-y-1",
							)
							.child(label(words.vault_overline(), Step::S2.size(), ASH))
							.child(
								figure(
									{
										let amount = sol_amount(player.lamports());
										if game.keeper_kind.get() == Some(KeeperKind::Simnet) {
											words.simnet_balance(&amount)
										} else {
											words.common_sol(&amount)
										}
									},
									Step::S3.size(),
									PAPER,
								)
								.test_id("vault-wallet"),
							),
					)
					.child(fitted_title(
						words.vault_title(),
						title_width,
						title_step,
						PAPER,
					))
					.child(filters)
					.children(entries),
			),
		)
		.child(
			View()
				.class("w-full shrink-0")
				.child(app_tabs(TabIcon::Box, spot)),
		)
}

fn holding_fast(
	nft: Nft,
	vault_set: &std::collections::HashSet<Nft>,
	loose_set: &std::collections::HashSet<Nft>,
	codex_map: &std::collections::HashMap<Nft, &reapers_rules::Absorption>,
	husk_map: &std::collections::HashMap<Nft, HuskPlace>,
	husks: &[WalletHusk],
) -> Holding {
	let place = husk_map.get(&nft).copied();
	let loose = loose_set.contains(&nft);
	let absorbed = codex_map.get(&nft).copied();
	match place {
		Some(HuskPlace::Escrowed) if absorbed.is_some_and(|entry| unburned(husks, entry)) => {
			return Holding::Unburned;
		}
		Some(HuskPlace::InWallet) => return Holding::InWallet,
		Some(HuskPlace::Escrowed) if !loose => return Holding::Escrowed,
		_ => {}
	}
	if vault_set.contains(&nft) {
		Holding::Held
	} else if loose {
		Holding::Loose
	} else if absorbed.is_some() {
		Holding::Absorbed
	} else {
		Holding::Listed
	}
}

fn nft_row(
	words: &dyn crate::l10n::Messages,
	game: Game,
	nft: Nft,
	holding: Holding,
	spot: Rgb,
	paired: bool,
) -> Element {
	let rarity = nft.rarity();
	let rarity_text = rarity_name(words, rarity);
	let title = nft.title();
	let seed = seed_for(&nft.id());
	let caption = if paired { Step::S3 } else { Step::S1 }.size();
	let status_size = if paired { Step::S3 } else { Step::S2 }.size();
	let marked_status = |text: &str| {
		let el = View()
			.class("flex-row items-center gap-2 shrink-0")
			.child(status_dot(true, spot, seed))
			.child(label(text, status_size, PAPER));
		(text.to_owned(), el)
	};

	let (status_text, trailing) = match holding {
		Holding::Listed => {
			let price = words.common_sol(&sol_amount(rarity.lamports()));
			let price_size = if paired { Step::S4 } else { Step::S3 }.size();
			let el = figure(price.clone(), price_size, PAPER);
			(price, el)
		}
		Holding::Held => marked_status(words.vault_held()),
		Holding::Loose => marked_status(words.vault_loose()),
		Holding::InWallet => marked_status(words.vault_in_wallet()),
		Holding::Escrowed => marked_status(words.vault_in_escrow()),
		Holding::Absorbed => {
			let text = words.vault_absorbed().to_owned();
			let el = label(&text, status_size, ASH);
			(text, el)
		}
		Holding::Unburned => {
			let text = words.codex_unburned().to_owned();
			let el = wound_words(label(&text, caption, PAPER), caption);
			(text, el)
		}
	};

	let layout = if paired {
		"flex-1 min-w-0 gap-4"
	} else {
		"w-full gap-3"
	};
	Pressable(format!("{title}, {rarity_text}, {status_text}"))
		.class(format!(
			"relative {layout} min-h-[60px] flex-row items-center px-1 py-2 active:bg-[{}]",
			SCRIM.hex()
		))
		.test_id(format!("vault-nft-{}", nft.id()))
		.on_press(move || {
			platform::tap();
			game.overlay.set(Some(Overlay::Nft(nft)));
		})
		.child(
			View()
				.aria_hidden(true)
				.child(husk_portrait(HuskPortraitProps {
					nft,
					size: if paired { 96 } else { 48 },
					spent: matches!(holding, Holding::Absorbed | Holding::Unburned),
				})),
		)
		.child(
			View()
				.class(if paired {
					"flex-1 min-w-0 gap-2"
				} else {
					"flex-1 min-w-0 gap-1"
				})
				.child(body(title, Step::S4.size(), PAPER))
				.child(
					View()
						.class(
							"w-full flex-row flex-wrap items-center justify-between gap-x-3 gap-y-1",
						)
						.child(
							View()
								.class("flex-row items-center gap-2")
								.child(pips(rarity_pips(rarity), seed))
								.child(label(rarity_text, caption, ASH)),
						)
						.child(trailing),
				),
		)
		.child(arrow(ASH, seed))
		.child(
			View()
				.class("absolute left-0 right-0 bottom-[-2px]")
				.child(divider(seed)),
		)
}

/// One NFT in full on a deckled Second Ink paper sheet: portrait, rarity
/// pips, ward and worth stats, and the single next action (buying,
/// releasing with a wound strike, or heading straight into a loose hunt).
#[allow(
	clippy::too_many_lines,
	reason = "one inspection sheet, read top to bottom"
)]
pub fn nft_sheet(game: Game, nft: Nft) -> Element {
	let words = use_l10n();
	let Some(player) = game.player() else {
		return View();
	};
	let spot = light();
	let husks = game.wallet_husks.get();
	let holding = holding_of(&player, &husks, nft);
	let rarity = nft.rarity();
	let busy = game.busy.get();
	let seed = seed_for(&nft.id());
	let mint = husks
		.iter()
		.find(|husk| husk.nft == nft)
		.map_or_else(|| nft.mock_mint(), |husk| husk.asset.to_string());
	let release = move || {
		game.change(
			move |keeper| async move { keeper.release(nft).await },
			move |done| {
				game.refresh_husks();
				if done && game.overlay.get_untracked() == Some(Overlay::Nft(nft)) {
					game.overlay.set(None);
					home();
				}
			},
		);
	};

	let veil_full = player.sightings().len() >= PlayerState::MAX_SIGHTINGS;
	let action = match holding {
		Holding::Listed => {
			let price = rarity.lamports();
			let button = Primary::new(words.vault_buy(), spot)
				.on_paper()
				.detail(words.common_sol(&sol_amount(price)))
				.test_id("vault-buy");
			if busy {
				button.state(State::Busy).print()
			} else if player.lamports() < price {
				button.disabled(words.refusal_insufficient_funds()).print()
			} else {
				button.on_press(move || {
					game.change_optimistic(
						move |state| state.acquire(nft),
						move |keeper| async move { keeper.acquire(nft).await },
						|_| {},
					);
				})
			}
		}
		Holding::Held => {
			let button = Secondary::new(words.vault_release())
				.on_paper()
				.destructive()
				.test_id("vault-release");
			View()
				.class("w-full gap-3")
				.child(body(
					if veil_full {
						words.refusal_veil_crowded()
					} else {
						words.vault_release_note()
					},
					Step::S3.size(),
					RAISED,
				))
				.child(if busy {
					button.state(State::Busy).print()
				} else if veil_full {
					button.state(State::Disabled).print()
				} else {
					// Releasing sends the player back to watch for the husk.
					button.on_press(release)
				})
		}
		Holding::InWallet | Holding::Escrowed => {
			let (text, note, id) = if holding == Holding::InWallet {
				(
					words.vault_release_wallet(),
					words.vault_release_wallet_note(),
					"vault-release-wallet",
				)
			} else {
				(
					words.vault_release_escrowed(),
					words.vault_release_escrowed_note(),
					"vault-release-escrowed",
				)
			};
			let button = Secondary::new(text).on_paper().destructive().test_id(id);
			View()
				.class("w-full gap-3")
				.child(body(
					if veil_full {
						words.refusal_veil_crowded()
					} else {
						note
					},
					Step::S3.size(),
					RAISED,
				))
				.child(if busy {
					button.state(State::Busy).print()
				} else if veil_full {
					button.state(State::Disabled).print()
				} else {
					button.on_press(release)
				})
		}
		Holding::Loose => {
			let sighting = player.sightings().iter().find(|s| s.nft == nft).copied();
			let untracked_now = game.now.get_untracked();
			// Subscribe to the clock only while this loose husk is still surfacing.
			let now = if sighting.is_some_and(|s| !s.has_surfaced(untracked_now)) {
				game.now.get()
			} else {
				untracked_now
			};
			match sighting {
				Some(sighting) if sighting.has_surfaced(now) => {
					let id = sighting.id;
					let button = Primary::new(words.sanctum_go_hunting(), spot)
						.on_paper()
						.test_id("vault-hunt-loose");
					View()
						.class("w-full gap-3")
						.child(body(words.vault_loose_note(), Step::S3.size(), RAISED))
						.child(if busy {
							button.state(State::Busy).print()
						} else {
							button.on_press(move || {
								game.overlay.set(None);
								open(Hunt { sighting: id });
							})
						})
				}
				Some(sighting) => {
					let wait =
						(sighting.surfaces_at.micros_since(now).max(1) + 999_999) / 1_000_000;
					Primary::new(words.vault_loose(), spot)
						.on_paper()
						.disabled(words.sanctum_surfacing(wait))
						.print()
				}
				None => {
					Secondary::new(words.vault_loose())
						.on_paper()
						.state(State::Disabled)
						.print()
				}
			}
		}
		Holding::Absorbed => {
			Secondary::new(words.vault_absorbed())
				.on_paper()
				.state(State::Disabled)
				.print()
		}
		Holding::Unburned => finish_burn_on(game, nft, Surface::Paper),
	};

	let title = nft.title();
	// Leave room for the collection name beside the portrait on small phones.
	let width = measure();
	let portrait_size = (width - 208.0).clamp(80.0, 128.0) as u32;
	let title_room = width - portrait_size as f32 - space::S4 as f32;
	PaperSheet::new(
		seed,
		vec![
			View()
				.class("w-full flex-row items-start gap-4")
				.child(
					View()
						.aria_hidden(true)
						.child(husk_portrait(HuskPortraitProps {
							nft,
							size: portrait_size,
							spent: matches!(holding, Holding::Absorbed | Holding::Unburned),
						})),
				)
				.child(
					View()
						.class("flex-1 min-w-0 gap-2")
						.child(
							View()
								.class("flex-row flex-wrap items-center gap-x-2 gap-y-1")
								.child(pips_on(rarity_pips(rarity), Surface::Paper, seed))
								.child(label(
									rarity_name(&*words, rarity),
									Step::S2.size(),
									RAISED,
								)),
						)
						.child(fitted_display(&title, title_room, Step::S6, KEY)),
				),
			View()
				.class("w-full pt-1")
				.child(
					StatRow::new(words.vault_ward(), rarity.ward().to_string())
						.on_paper()
						.view(),
				)
				.child(
					StatRow::new(
						words.vault_worth(),
						words.vault_worth_value(rarity.xp(), rarity.anima()),
					)
					.on_paper()
					.view(),
				)
				.child(
					StatRow::new(words.vault_mint(), short_address(&mint))
						.on_paper()
						.unruled()
						.view(),
				),
			View().class("w-full pt-1").child(action),
			View().class("w-full items-center pt-3").child(
				Quiet::new(words.common_close())
					.on_paper()
					.centered()
					.test_id("sheet-dismiss")
					.on_press(move || game.overlay.set(None)),
			),
		],
	)
	.title(title)
	.test_id("sheet")
	.overlay(move || game.overlay.set(None))
}
