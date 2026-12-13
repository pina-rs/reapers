//! Every reaper the player holds — each printed in its own class's spot
//! light (§3) — the one that hunts tonight, and the wallet that proves the
//! NFT ones.

#[cfg(any(debug_assertions, test, reapers_remote))]
use std::rc::Rc;

use leptoskit::prelude::*;
use reapers_rules::PlayerState;
#[cfg(any(debug_assertions, test, reapers_remote))]
use reapers_rules::Refusal;
#[cfg(any(debug_assertions, test, reapers_remote))]
use solana_kit_core::Address;

use super::open;
use super::with_player;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::backend::ChainStatus;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::backend::KeeperError;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_remote))]
use crate::backend::KeeperKind;
use crate::l10n::Messages as _;
use crate::lookups::class_name;
use crate::lookups::gift_name;
use crate::lookups::light_name;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::lookups::refusal_message;
use crate::lookups::temperament_name;
use crate::platform;
use crate::routes::Route;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::Rgb;
use crate::theme::SCRIM;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::light as class_light;
use crate::theme::roman_numeral;
use crate::theme::seed_for;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_remote))]
use crate::theme::sol_amount;
use crate::theme::space;
use crate::theme::stroke;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::fitted_display;
use crate::ui::fitted_title;
use crate::ui::ink::Mark;
use crate::ui::ink::Plate;
use crate::ui::ink::Recipe;
use crate::ui::kit::BackButton;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::kit::Field;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::kit::FieldState;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::kit::Primary;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::kit::Quiet;
use crate::ui::kit::Row;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::kit::Secondary;
use crate::ui::kit::SectionHeading;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::kit::Slip;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_remote))]
use crate::ui::kit::StatRow;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::kit::State;
use crate::ui::kit::class_mark;
use crate::ui::kit::divider;
use crate::ui::kit::measure;
use crate::ui::kit::stamp;
use crate::ui::label;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::light;
use crate::ui::prose;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::ui::status_body;
#[cfg(any(debug_assertions, test, reapers_remote))]
use crate::wallet::device_wallet;

/// What the roster has asked the server about the chain.
#[cfg(any(debug_assertions, test, reapers_remote))]
#[derive(Clone, Debug, PartialEq, Eq)]
enum Chain {
	Unasked,
	Asking,
	Known(Option<ChainStatus>),
	Unreachable,
}

#[cfg(any(debug_assertions, test, reapers_remote))]
#[derive(Clone, Copy)]
struct Panel {
	chain: RwSignal<Chain>,
	busy: RwSignal<bool>,
	failure: RwSignal<Option<String>>,
	asset: RwSignal<String>,
	submitted: RwSignal<bool>,
}

#[cfg(any(debug_assertions, test, reapers_remote))]
fn panel() -> Panel {
	thread_local! {
		static PANEL: Panel = crate::ui::lasting(|| Panel {
			chain: RwSignal::new(Chain::Unasked),
			busy: RwSignal::new(false),
			failure: RwSignal::new(None),
			asset: RwSignal::new(String::new()),
			submitted: RwSignal::new(false),
		});
	}
	PANEL.with(|panel| *panel)
}

/// Asks the server what chain it verifies against.
#[cfg(any(debug_assertions, test, reapers_remote))]
fn ask_chain(game: Game, panel: Panel) {
	let Some(keeper) = game.keeper() else {
		return;
	};
	panel.chain.set(Chain::Asking);
	platform::spawn(async move {
		panel.chain.set(match keeper.chain_status().await {
			Ok(status) => Chain::Known(status),
			Err(_) => Chain::Unreachable,
		});
	});
}

/// Runs a wallet action, one at a time, and says what went wrong when it
/// does. Wallet cancellation, missing transports and launcher failures are
/// a failed action, never a successful link or import.
#[cfg(any(debug_assertions, test, reapers_remote))]
fn run(
	game: Game,
	panel: Panel,
	action: impl AsyncFnOnce() -> Result<Option<reapers_rules::PlayerState>, KeeperError> + 'static,
) {
	if panel.busy.get_untracked() {
		return;
	}
	panel.busy.set(true);
	panel.failure.set(None);
	platform::spawn(async move {
		let result = action().await;
		panel.busy.set(false);
		match result {
			Err(error) => {
				panel.failure.set(Some(match (&error, error.refusal()) {
					(KeeperError::Chain(failure), _) => {
						crate::lookups::chain_failure_message(crate::app::messages(), failure)
							.to_owned()
					}
					(_, Some(refusal)) => {
						refusal_message(crate::app::messages(), refusal).to_owned()
					}
					(_, None) => crate::app::messages().common_unreachable().to_owned(),
				}));
			}
			Ok(Some(player)) => {
				game.books.set(crate::state::Books::Open(player));
			}
			Ok(None) => {
				game.reload().await;
				ask_chain(game, panel);
			}
		}
	});
}

/// A visible flat badge on the active reaper card: spot fill under a key
/// frame with key text (≥ 4.78:1 across all six lights).
fn active_badge(text: &str, spot: Rgb, seed: u32) -> Element {
	let width = ((text.chars().count() as f32 * 7.5) + 18.0).clamp(80.0, 180.0);
	let plate = Plate::new(width, 24.0).stroke(
		&Recipe::twice(Mark::frame(width, 24.0, 1.5), seed),
		KEY,
		stroke::CARD,
	);
	View()
		.class(format!("relative self-start px-2 py-1 bg-[{}]", spot.hex()))
		.child(plate.over())
		.child(label(text, Step::S1.size(), KEY))
}

/// The roster.
pub fn page() -> Element {
	with_player(roster_page)
}

fn roster_page(player: &PlayerState) -> Element {
	let game = Game::get();
	let words = crate::app::messages();
	#[cfg(any(debug_assertions, test, reapers_remote))]
	let spot = light();
	#[cfg(any(debug_assertions, test, reapers_remote))]
	let panel = panel();
	#[cfg(any(debug_assertions, test, reapers_remote))]
	let busy = panel.busy.get();
	#[cfg(not(any(debug_assertions, test, reapers_remote)))]
	let busy = false;
	let locked = !player.sightings().is_empty();
	let wide = platform::viewport().0 >= f64::from(2 * space::COLUMN_OUTER);
	let width = if wide {
		2 * space::COLUMN_OUTER
	} else {
		space::COLUMN_OUTER
	};
	let caption = if wide { Step::S2 } else { Step::S1 };
	let mut cards = vec![
		View()
			.class("w-full flex-row items-center justify-between gap-3")
			.child(label(words.roster_overline(), Step::S2.size(), ASH))
			.child(figure(
				words.sanctum_roster(player.reapers().len() as i64),
				if wide { Step::S3 } else { Step::S2 }.size(),
				PAPER,
			)),
		fitted_title(
			words.roster_title(),
			measure(),
			if wide { Step::S7 } else { Step::S6 },
			PAPER,
		),
		if wide {
			body(words.roster_intro(), Step::S4.size(), PAPER)
		} else {
			aside(words.roster_intro())
		},
	];
	if player.reapers().len() > 1 && locked {
		cards.push(aside(words.refusal_reaper_busy()));
	}
	for reaper in player.reapers() {
		let active = player.active_reaper_id() == Some(reaper.id());
		let featured = wide && active;
		// Reserve both insets, the gap and the 72 pt level stamp.
		let inset = if featured { space::S5 } else { space::S3 };
		let name_room = (measure() - (2 * inset + space::S3 + 72) as f32).max(140.0);
		let genome = reaper.genome();
		let reaper_spot = class_light(genome.reaper_class);
		let soul = reaper.soul();
		let id = reaper.id().to_owned();
		let seed = seed_for(&id);
		let level_roman = roman_numeral(reaper.level());
		let kind = if reaper.is_nft() {
			words.roster_nft()
		} else {
			words.roster_starter()
		};
		let calling_light = words.roster_light(
			class_name(words, genome.reaper_class),
			light_name(words, genome.reaper_class),
		);
		let soul_line = format!(
			"{} · {}",
			gift_name(words, soul.gift),
			temperament_name(words, soul.temperament)
		);
		let mut info = View()
			.class(if featured {
				"flex-1 min-w-0 gap-2"
			} else {
				"flex-1 min-w-0 gap-1"
			})
			.child(
				View()
					.class("flex-row items-center gap-2")
					.child(
						View()
							.aria_hidden(true)
							.child(class_mark(reaper_spot, seed)),
					)
					.child(View().class("flex-1 min-w-0").child(label(
						&calling_light,
						caption.size(),
						PAPER,
					))),
			)
			.child(fitted_display(
				genome.name(),
				name_room,
				if featured { Step::S6 } else { Step::S5 },
				PAPER,
			))
			.child(if featured {
				body(kind, Step::S4.size(), PAPER)
			} else {
				aside(kind)
			})
			.child(label(
				&soul_line,
				caption.size(),
				if wide { PAPER } else { ASH },
			));
		if active {
			info = info.child(View().class("pt-1").child(active_badge(
				words.roster_active(),
				reaper_spot,
				seed,
			)));
		}
		let stamp_el = stamp(&level_roman, reaper_spot, seed.wrapping_add(7));
		let test_id = format!("roster-reaper-{}", reaper.id());
		if active {
			let w = measure();
			let height = if featured { 212.0 } else { 148.0 };
			let border = Plate::new(w, height).stroke(
				&Recipe::twice(Mark::frame(w, height, 2.5), seed),
				PAPER,
				stroke::CARD,
			);
			// The active reaper is already selected: render as a non-interactive
			// framed card (with the border painted behind content) rather than a
			// dead focusable button.
			cards.push(
				View()
					.class(format!(
						"relative w-full flex-row items-center gap-3 p-[{inset}px] {}",
						if featured { class::SCRIM_BG } else { "" }
					))
					.test_id(test_id)
					.accessibility_label(format!(
						"{}, {calling_light}, {} {level_roman}, {kind}, {soul_line}, {}",
						genome.name(),
						words.common_level(),
						words.roster_active()
					))
					.child(border.over())
					.child(info)
					.child(stamp_el),
			);
		} else {
			let accessible = format!(
				"{}, {calling_light}, {} {level_roman}, {kind}, {soul_line}",
				genome.name(),
				words.common_level()
			);
			let card = Pressable(accessible)
				.class(format!(
					"relative w-full flex-row items-center gap-3 px-3 py-3 active:bg-[{}]",
					SCRIM.hex()
				))
				.aria_pressed(false)
				.test_id(test_id)
				.child(info)
				.child(stamp_el)
				.child(
					View()
						.class("absolute left-0 right-0 bottom-[-2px]")
						.child(divider(seed)),
				);
			cards.push(if busy || locked {
				card.enabled(false)
			} else {
				card.on_press(move || {
					platform::tap();
					let preview_id = id.clone();
					let request_id = id.clone();
					game.change_optimistic(
						move |state| state.select_reaper(&preview_id),
						move |keeper| async move { keeper.select_reaper(&request_id).await },
						|_| {},
					);
				})
			});
		}
	}

	cards.push(
		View().class("w-full pt-2").child(
			Row::new(words.sanctum_studio())
				.status(words.sanctum_studio_detail())
				.on_press(|| open(Route::Studio)),
		),
	);
	let reapers = View()
		.class(if wide {
			"flex-1 min-w-0 gap-4"
		} else {
			"w-full gap-3"
		})
		.children(cards);
	let mut entries = vec![
		View()
			.class(if wide { "w-full" } else { "w-full pt-4" })
			.child(SectionHeading::new(words.roster_linked()).view()),
	];

	match game.keeper_kind.get() {
		#[cfg(any(debug_assertions, test, reapers_simnet))]
		Some(KeeperKind::Simnet) => {
			let wallet = game
				.simnet()
				.map(|chain| chain.wallet())
				.unwrap_or_default();
			entries.push(StatRow::new(words.roster_network(), words.simnet_network_name()).view());
			entries.push(StatRow::new(words.simnet_wallet(), wallet).address().view());
			entries.push(
				StatRow::new(
					words.roster_balance(),
					words.common_sol(&sol_amount(player.lamports())),
				)
				.view(),
			);
			entries.push(if wide {
				prose(words.roster_simnet())
			} else {
				aside(words.roster_simnet())
			});
			entries.push(Row::new(words.sanctum_simnet()).on_press(|| open(Route::Simnet)));
		}
		#[cfg(any(debug_assertions, test, reapers_remote))]
		Some(KeeperKind::Server) => entries.extend(chain_panel(game, panel, spot)),
		_ => entries.push(aside(words.roster_offline())),
	}

	#[cfg(any(debug_assertions, test, reapers_remote))]
	if let Some(message) = panel.failure.get() {
		entries.push(
			View()
				.class("w-full pt-2")
				.child(Slip::new(message).torn().full_width().view()),
		);
	}

	let wallet = View()
		.class(if wide {
			"flex-1 min-w-0 gap-3"
		} else {
			"w-full gap-3"
		})
		.children(entries);
	let columns = View()
		.class(if wide {
			format!(
				"w-full flex-row items-start gap-[{}px] pt-4",
				2 * space::MARGIN
			)
		} else {
			"w-full gap-3".to_owned()
		})
		.child(reapers)
		.child(wallet);
	View()
		.class("flex-1 min-h-screen w-full bg-[#342f33]")
		.test_id("roster")
		.child(
			ScrollView().class("flex-1 w-full").child(
				View()
					.class(format!(
						"w-full max-w-[{width}px] self-center px-[{}px] pt-safe-offset-2 pb-safe-offset-8 gap-3",
						space::MARGIN
					))
					.child(BackButton::new().back_or_home())
					.child(columns),
			),
		)
}

/// The server's chain, the linked wallet, and the ways to link one and to
/// bring a reaper NFT in.
#[cfg(any(debug_assertions, test, reapers_remote))]
fn chain_panel(game: Game, panel: Panel, spot: Rgb) -> Vec<Element> {
	let words = crate::app::messages();
	let busy = panel.busy.get();
	let status = match panel.chain.get() {
		Chain::Unasked => {
			ask_chain(game, panel);
			return vec![status_body(words.common_loading(), Step::S3.size(), ASH)];
		}
		Chain::Asking => {
			return vec![status_body(words.common_loading(), Step::S3.size(), ASH)];
		}
		Chain::Unreachable => {
			return vec![
				Slip::new(words.common_unreachable())
					.torn()
					.full_width()
					.view(),
				Quiet::new(words.common_retry()).on_press(move || ask_chain(game, panel)),
			];
		}
		Chain::Known(None) => return vec![aside(words.roster_offline())],
		Chain::Known(Some(status)) => status,
	};

	let wallet = device_wallet();
	let can_connect = wallet.available();
	let mut entries = vec![StatRow::new(words.roster_network(), status.chain.clone()).view()];
	if let Some(address) = &status.wallet {
		entries.push(
			StatRow::new(words.roster_linked(), address.clone())
				.address()
				.view(),
		);
		if let Some(lamports) = status.lamports {
			entries.push(
				StatRow::new(
					words.roster_balance(),
					words.common_sol(&sol_amount(lamports)),
				)
				.view(),
			);
		}
	}
	entries.push(aside(words.roster_link_help()));

	// One Primary per screen: connecting a wallet is Primary only when no
	// wallet is linked yet; once linked, re-connecting and refreshing are Secondary.
	let connect_action = {
		let status_clone = status.clone();
		move || {
			let status = status_clone.clone();
			run(game, panel, async move || {
				let keeper = game
					.keeper()
					.ok_or_else(|| KeeperError::unavailable("no keeper"))?;
				let prover: Rc<dyn crate::wallet::WalletProver> = Rc::from(device_wallet());
				keeper.connect_wallet(&status, &*prover).await?;
				Ok(None)
			});
		}
	};
	let connect_el = if status.wallet.is_none() {
		let btn = Primary::new(words.roster_connect(), spot).test_id("roster-connect");
		if busy {
			btn.state(State::Busy).print()
		} else if !can_connect {
			btn.disabled(words.roster_wallet_unsupported()).print()
		} else if !status.wallets_enabled() {
			btn.disabled(words.roster_unconfigured()).print()
		} else {
			btn.on_press(connect_action)
		}
	} else {
		let btn = Secondary::new(words.roster_connect()).test_id("roster-connect");
		if busy {
			btn.state(State::Busy).print()
		} else if !can_connect || !status.wallets_enabled() {
			btn.state(State::Disabled).print()
		} else {
			btn.on_press(connect_action)
		}
	};
	entries.push(connect_el);

	let refresh = Secondary::new(words.roster_refresh());
	entries.push(if busy {
		refresh.state(State::Busy).print()
	} else {
		refresh.on_press(move || run(game, panel, async move || Ok(None)))
	});

	if status.collection.is_none() {
		entries.push(
			View()
				.class("w-full pt-2")
				.child(aside(words.roster_unconfigured())),
		);
		return entries;
	}

	entries.push(
		View()
			.class("w-full pt-4")
			.child(SectionHeading::new(words.roster_import()).view()),
	);
	entries.push(aside(words.roster_import_help()));

	let raw_address = panel.asset.get();
	let empty = raw_address.trim().is_empty();
	let valid_address = !empty && raw_address.trim().parse::<Address>().is_ok();
	let show_error = panel.submitted.get() && !empty && !valid_address;
	let field_state = if busy {
		FieldState::Disabled
	} else if empty {
		FieldState::Empty
	} else if show_error {
		FieldState::Error(words.roster_address_invalid().to_owned())
	} else {
		FieldState::Filled
	};
	entries.push(
		Field::new(words.roster_asset(), "roster-asset")
			.value(raw_address)
			.placeholder(words.roster_asset())
			.autocomplete("off")
			.state(field_state)
			.on_change(move |text| {
				panel.submitted.set(false);
				panel.asset.set(text.to_owned());
			}),
	);

	let import_btn = Secondary::new(words.roster_import()).test_id("roster-import");
	if busy {
		entries.push(import_btn.state(State::Busy).print());
	} else if status.wallet.is_none() {
		entries.push(import_btn.state(State::Disabled).print());
		entries.push(aside(words.roster_link_required()));
	} else if empty {
		entries.push(import_btn.state(State::Disabled).print());
	} else {
		entries.push(import_btn.on_press(move || {
			let address = panel.asset.get_untracked().trim().to_owned();
			if address.parse::<Address>().is_err() {
				panel.failure.set(None);
				panel.submitted.set(true);
				return;
			}
			panel.submitted.set(false);
			run(game, panel, async move || {
				if address.parse::<Address>().is_err() {
					return Err(Refusal::NotOwned.into());
				}
				let keeper = game
					.keeper()
					.ok_or_else(|| KeeperError::unavailable("no keeper"))?;
				let player = keeper.import_reaper(&address).await?;
				panel.asset.set(String::new());
				Ok(Some(player))
			});
		}));
	}

	if let Some(market) = status.marketplace_uri.clone() {
		entries.push(
			View()
				.class("w-full pt-3")
				.child(aside(words.roster_buy_help())),
		);
		let buy = Secondary::new(words.roster_buy());
		entries.push(if busy {
			buy.state(State::Busy).print()
		} else {
			buy.on_press(move || {
				let market = market.clone();
				run(game, panel, async move || {
					if !market.starts_with("https://") {
						return Err(KeeperError::unavailable(
							"the marketplace is not an HTTPS page",
						));
					}
					platform::open_url(&market)
						.await
						.map_err(KeeperError::unavailable)?;
					Ok(None)
				});
			})
		});
	}
	entries
}
