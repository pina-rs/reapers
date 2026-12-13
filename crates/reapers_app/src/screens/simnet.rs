//! The simnet's explorer: the burner wallet, the program's addresses, and
//! every transaction the wallet has signed, newest first — printed on the
//! vigil page with deckled paper sheets for inspecting transactions and
//! confirming resets.

use std::rc::Rc;

use leptoskit::prelude::*;
#[cfg(any(debug_assertions, test, reapers_simnet))]
use solana_kit_core::Hash;

use super::back_or_home;
use super::home;
use super::with_player;
use crate::l10n::Messages as _;
use crate::lookups::simnet_instruction_name;
use crate::lookups::simnet_role_name;
use crate::platform;
use crate::simnet::FaucetReceipt;
use crate::simnet::SimnetChain;
use crate::simnet::SimnetInstruction;
use crate::simnet::SimnetTransaction;
use crate::simnet::SurfpoolFaucet;
use crate::simnet::SurfpoolRpc;
use crate::state::Game;
use crate::state::Overlay;
use crate::theme::ASH;
use crate::theme::KEY;
use crate::theme::PAPER;
use crate::theme::RAISED;
use crate::theme::Step;
use crate::theme::WOUND;
use crate::theme::class;
use crate::theme::seed_for;
use crate::theme::short_address;
use crate::theme::sol_amount;
use crate::theme::space;
use crate::ui::alert_body;
use crate::ui::aside;
use crate::ui::body;
use crate::ui::figure;
use crate::ui::fitted_display;
use crate::ui::fitted_title;
use crate::ui::kit::BackButton;
use crate::ui::kit::ErrorPage;
use crate::ui::kit::PaperSheet;
use crate::ui::kit::Quiet;
use crate::ui::kit::Row;
use crate::ui::kit::Secondary;
use crate::ui::kit::SectionHeading;
use crate::ui::kit::Slip;
use crate::ui::kit::StatRow;
use crate::ui::kit::State;
use crate::ui::kit::Surface;
use crate::ui::kit::divider;
use crate::ui::kit::measure;
use crate::ui::kit::tally;
use crate::ui::label;
use crate::ui::light;
use crate::ui::section_label;
use crate::ui::wound_words;

/// An address in full, under its name, for copying and wrapping cleanly on
/// narrow phones.
fn address_row(name: &str, value: impl Into<String>, surface: Surface) -> Element {
	StatRow::new(name, value).surface(surface).address().view()
}

/// The explorer.
pub fn page() -> Element {
	with_player(simnet_page)
}

fn simnet_page(player: &reapers_rules::PlayerState) -> Element {
	let game = Game::get();
	let words = crate::app::messages();
	let Some(chain) = game.simnet() else {
		return ErrorPage::new(
			words.simnet_unavailable_title(),
			words.simnet_unavailable_body(),
			words.common_back(),
			light(),
		)
		.on_action(back_or_home);
	};
	let transactions = game.ledger.get();
	let burned = transactions
		.iter()
		.filter(|transaction| transaction.instruction == SimnetInstruction::Burn)
		.count();
	let wallet = chain.wallet();

	let wide = platform::viewport().0 >= f64::from(2 * space::COLUMN_OUTER);
	let column = if wide {
		"flex-1 min-w-0 gap-3"
	} else {
		"w-full gap-3"
	};
	let pair = if wide {
		format!(
			"w-full flex-row items-stretch gap-[{}px] pt-4",
			2 * space::MARGIN
		)
	} else {
		"w-full gap-3".to_owned()
	};
	let heading = View()
		.class(pair.clone())
		.child(
			View()
				.class(column)
				.child(label(words.simnet_overline(), Step::S2.size(), ASH))
				.child(fitted_title(
					words.simnet_title(),
					measure(),
					if wide { Step::S7 } else { Step::S6 },
					PAPER,
				)),
		)
		.child(View().class(column).child(if wide {
			body(words.simnet_intro(), Step::S4.size(), PAPER)
		} else {
			body(words.simnet_intro(), Step::S3.size(), PAPER)
		}));

	let mut entries = Vec::new();
	if let Some(rpc) = game.surfpool() {
		entries.push(surfpool_panel(game, &rpc, &wallet));
	} else if let Some(problem) = game.surfpool_problem.get() {
		entries.push(
			Slip::new(words.simnet_local_rpc_config(&problem))
				.torn()
				.full_width()
				.test_id("simnet-local-rpc-config")
				.view(),
		);
	}
	entries.extend([
		View()
			.class("w-full pt-3")
			.child(SectionHeading::new(words.simnet_addresses()).view()),
		StatRow::new(words.roster_network(), words.simnet_network_name()).view(),
		StatRow::new(words.simnet_burned(), burned.to_string()).view(),
		address_row(words.simnet_wallet(), wallet, Surface::Vigil),
		address_row(
			words.simnet_role_program(),
			SimnetChain::program().to_string(),
			Surface::Vigil,
		),
		address_row(
			words.simnet_role_keeper(),
			SimnetChain::keeper().to_string(),
			Surface::Vigil,
		),
	]);
	let addresses = View().class(column).children(entries);
	let count = transactions.len();
	let mut entries = vec![if wide {
		let seed = seed_for(words.simnet_transactions());
		View()
			.class("w-full pt-3 gap-2")
			.child(
				View()
					.class("w-full flex-row items-center gap-3")
					.child(section_label(
						words.simnet_transactions(),
						Step::S3.size(),
						PAPER,
					))
					.child(
						View()
							.class("flex-1 min-w-0 overflow-hidden")
							.aria_hidden(true)
							.child(tally(
								u32::try_from(count).unwrap_or(u32::MAX),
								6,
								light(),
								seed,
							)),
					)
					.child(figure(count.to_string(), Step::S4.size(), PAPER)),
			)
			.child(divider(seed))
	} else {
		View().class("w-full pt-4").child(
			SectionHeading::new(words.simnet_transactions())
				.detail(count.to_string())
				.view(),
		)
	}];
	if transactions.is_empty() {
		entries.push(aside(words.simnet_empty()));
	}
	for transaction in transactions.iter().rev() {
		entries.push(transaction_row(game, transaction));
	}
	let history = View().class("w-full gap-3").children(entries);
	let activity = View()
		.class(column)
		.class("justify-between")
		.child(history)
		.child(
			View().class("w-full pt-6").child(
				Secondary::new(words.simnet_reset())
					.detail(words.simnet_reset_detail())
					.destructive()
					.test_id("simnet-reset")
					.on_press(move || game.overlay.set(Some(Overlay::ConfirmReset))),
			),
		);

	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.test_id("simnet")
		.child(
			ScrollView().class("flex-1 w-full").child(
				View()
					.class(format!(
						"w-full max-w-[{}px] self-center px-[{}px] pt-safe-offset-2 pb-safe-offset-8 gap-3",
						if wide {
							2 * space::COLUMN_OUTER
						} else {
							space::COLUMN_OUTER
						},
						space::MARGIN
					))
					.child(
						View()
							.class(
								"w-full flex-row flex-wrap items-center justify-between gap-x-3 gap-y-1",
							)
							.child(BackButton::new().back_or_home())
							.child(figure(
								words.common_sol(&sol_amount(player.lamports())),
								if wide { Step::S4 } else { Step::S3 }.size(),
								PAPER,
							)),
					)
					.child(heading)
					.child(View().class(pair).child(addresses).child(activity)),
			),
		)
}

fn transaction_row(game: Game, transaction: &SimnetTransaction) -> Element {
	let words = crate::app::messages();
	let instruction = simnet_instruction_name(words, transaction.instruction);
	let subject = transaction.nft.map_or_else(
		|| words.common_sol(&sol_amount(transaction.lamports)),
		|nft| nft.title(),
	);
	let slot = words.simnet_slot_value(transaction.slot);
	let signature = transaction.signature.clone();
	Row::new(instruction)
		.status(format!("{subject} · {slot}"))
		.figure(short_address(&transaction.signature))
		.test_id(format!("simnet-tx-{}", transaction.signature))
		.on_press(move || {
			game.overlay
				.set(Some(Overlay::Transaction(signature.clone())));
		})
}

/// What happened when a specific transaction (keyed by its signature) was
/// sent to the local validator, so state never leaks between sheets.
#[cfg(any(debug_assertions, test, reapers_simnet))]
#[derive(Clone, Debug, PartialEq, Eq)]
enum SendState {
	Sending(String),
	Done(String, Result<String, String>),
}

#[cfg(any(debug_assertions, test, reapers_simnet))]
fn sent() -> RwSignal<Option<SendState>> {
	thread_local! {
		static SENT: RwSignal<Option<SendState>> = crate::ui::lasting(|| RwSignal::new(None));
	}
	SENT.with(|sent| *sent)
}

/// Signs `transaction` again over the validator's blockhash and sends it.
#[cfg(any(debug_assertions, test, reapers_simnet))]
fn send_local(chain: Rc<SimnetChain>, rpc: Rc<SurfpoolRpc>, transaction: SimnetTransaction) {
	let sent = sent();
	let key = transaction.signature.clone();
	sent.set(Some(SendState::Sending(key.clone())));
	platform::spawn(async move {
		let words = crate::app::messages();
		let outcome = async {
			let blockhash: Hash = rpc
				.latest_blockhash()
				.await
				.map_err(|error| error.to_string())?
				.parse()
				.map_err(|_| words.simnet_bad_blockhash().to_owned())?;
			let wire = chain
				.rebuild(&transaction, blockhash)
				.map_err(|error| error.to_string())?
				.ok_or_else(|| words.simnet_airdrop_cannot_replay().to_owned())?;
			let signature = rpc
				.send_transaction(&wire)
				.await
				.map_err(|error| error.to_string())?;
			rpc.await_confirmation(&signature)
				.await
				.map_err(|error| error.to_string())?;
			Ok(signature)
		}
		.await;
		sent.set(Some(SendState::Done(key, outcome)));
	});
}

/// One transaction in full on a deckled Second Ink paper sheet.
pub fn transaction_sheet(game: Game, signature: &str) -> Element {
	let words = crate::app::messages();
	let Some(transaction) = game
		.ledger
		.get()
		.into_iter()
		.find(|transaction| transaction.signature == signature)
	else {
		return View();
	};
	let instruction = simnet_instruction_name(words, transaction.instruction);
	let title = transaction.nft.map_or_else(
		|| words.common_sol(&sol_amount(transaction.lamports)),
		|nft| nft.title(),
	);
	let mut entries = vec![
		label(instruction, Step::S2.size(), RAISED),
		fitted_display(&title, measure(), Step::S6, KEY),
		StatRow::new(words.simnet_status(), words.simnet_finalized())
			.on_paper()
			.view(),
		StatRow::new(words.simnet_slot(), transaction.slot.to_string())
			.on_paper()
			.view(),
	];
	if transaction.lamports > 0 {
		entries.push(
			StatRow::new(
				words.simnet_amount(),
				words.common_sol(&sol_amount(transaction.lamports)),
			)
			.on_paper()
			.view(),
		);
	}
	entries.push(address_row(
		words.simnet_signature(),
		transaction.signature.clone(),
		Surface::Paper,
	));
	entries.push(
		StatRow::new(
			words.simnet_wire(),
			match &transaction.wire {
				Some(wire) if transaction.wire_verifies() => {
					words.simnet_wire_value(wire.len() as i64)
				}
				Some(_) => words.simnet_receipt_fails().to_owned(),
				None => words.simnet_wire_none().to_owned(),
			},
		)
		.on_paper()
		.view(),
	);
	entries.push(
		View().class("w-full pt-3").child(
			SectionHeading::new(words.simnet_accounts())
				.on_paper()
				.view(),
		),
	);
	for account in &transaction.accounts {
		entries.push(address_row(
			simnet_role_name(words, account.role),
			account.address.clone(),
			Surface::Paper,
		));
	}
	if transaction.instruction == SimnetInstruction::Burn {
		let verifies = transaction.receipt_verifies();
		entries.push(
			View().class("w-full pt-3").child(
				SectionHeading::new(words.simnet_receipt())
					.on_paper()
					.view(),
			),
		);
		entries.push(body(words.simnet_receipt_body(), Step::S3.size(), RAISED));
		entries.push(
			StatRow::new(
				words.simnet_receipt(),
				if verifies {
					words.simnet_receipt_passes()
				} else {
					words.simnet_receipt_fails()
				},
			)
			.on_paper()
			.view(),
		);
	}
	#[cfg(any(debug_assertions, test, reapers_simnet))]
	if let (Some(_), Some(_), Some(_)) = (game.simnet(), game.surfpool(), &transaction.wire) {
		let mut sending = false;
		match sent().get() {
			Some(SendState::Sending(ref key)) if key == &transaction.signature => {
				sending = true;
			}
			Some(SendState::Done(ref key, Ok(ref confirmed_sig)))
				if key == &transaction.signature =>
			{
				entries.push(
					StatRow::new(words.simnet_sent_local(), short_address(confirmed_sig))
						.on_paper()
						.view(),
				);
			}
			Some(SendState::Done(ref key, Err(ref reason))) if key == &transaction.signature => {
				entries.push(wound_words(
					alert_body(
						words.simnet_local_rpc_failure(reason),
						Step::S3.size(),
						WOUND,
					),
					Step::S3.size(),
				));
			}
			_ => {}
		}
		let transaction = transaction.clone();
		let btn = Secondary::new(if sending {
			words.simnet_sending()
		} else {
			words.simnet_send_local()
		})
		.on_paper()
		.test_id("simnet-send-local");
		entries.push(View().class("w-full pt-2").child(if sending {
			btn.state(State::Busy).print()
		} else {
			btn.on_press(move || {
				if let (Some(chain), Some(rpc)) = (game.simnet(), game.surfpool()) {
					send_local(chain, rpc, transaction.clone());
				}
			})
		}));
	}
	// A transaction the wallet sent to devnet can be looked up there.
	if game
		.cluster()
		.is_some_and(|cluster| cluster.name == crate::chain::ClusterName::Devnet)
	{
		let url = format!(
			"https://explorer.solana.com/tx/{}?cluster=devnet",
			transaction.signature
		);
		entries.push(
			View().class("w-full pt-2").child(
				Secondary::new(words.chain_explorer())
					.on_paper()
					.test_id("chain-explorer")
					.on_press(move || {
						let url = url.clone();
						crate::platform::spawn(async move {
							let _ = crate::platform::open_url(&url).await;
						});
					}),
			),
		);
	}
	entries.push(
		View().class("w-full items-center pt-3").child(
			Quiet::new(words.common_close())
				.on_paper()
				.centered()
				.test_id("sheet-dismiss")
				.on_press(move || game.overlay.set(None)),
		),
	);
	PaperSheet::new(seed_for(&transaction.signature), entries)
		.title(title)
		.test_id("sheet")
		.overlay(move || game.overlay.set(None))
}

/// Asks on a deckled paper sheet, then starts the simnet over and goes
/// back to the threshold.
pub fn reset_dialog(game: Game) -> Element {
	let words = crate::app::messages();
	PaperSheet::new(
		seed_for(words.simnet_reset()),
		vec![
			wound_words(
				section_label(words.simnet_reset(), Step::S2.size(), WOUND),
				Step::S2.size(),
			),
			body(words.simnet_reset_body(), Step::S4.size(), KEY),
			View().class("w-full gap-2 pt-2").child(
				Secondary::new(words.simnet_reset())
					.on_paper()
					.destructive()
					.test_id("simnet-reset-confirm")
					.on_press(move || {
						game.overlay.set(None);
						game.start_over(|done| {
							if done {
								home();
							}
						});
					}),
			),
			View().class("w-full items-center pt-3").child(
				Quiet::new(words.simnet_cancel())
					.on_paper()
					.centered()
					.on_press(move || game.overlay.set(None)),
			),
		],
	)
	.title(words.simnet_reset())
	.test_id("dialog")
	.overlay(move || game.overlay.set(None))
}

/// The panel's own state, for the wallet it was opened for.
#[derive(Clone, Copy)]
struct Local {
	wallet: RwSignal<String>,
	checking: RwSignal<bool>,
	airdropping: RwSignal<bool>,
	healthy: RwSignal<Option<bool>>,
	genesis: RwSignal<Option<String>>,
	balance: RwSignal<Option<u64>>,
	receipt: RwSignal<Option<FaucetReceipt>>,
	failure: RwSignal<Option<String>>,
}

fn local() -> Local {
	thread_local! {
		static LOCAL: Local = crate::ui::lasting(|| Local {
			wallet: RwSignal::new(String::new()),
			checking: RwSignal::new(false),
			airdropping: RwSignal::new(false),
			healthy: RwSignal::new(None),
			genesis: RwSignal::new(None),
			balance: RwSignal::new(None),
			receipt: RwSignal::new(None),
			failure: RwSignal::new(None),
		});
	}
	LOCAL.with(|local| *local)
}

fn faucet(game: Game, rpc: &Rc<SurfpoolRpc>) -> SurfpoolFaucet {
	SurfpoolFaucet::new(game.prefs(), rpc.clone(), Rc::new(platform::now))
}

/// Reads the validator: its health, its genesis, and the burner's balance
/// there. The faucet's record is read first: one that cannot be read is the
/// panel's own problem, and must not be mistaken for a fresh slate.
fn check(game: Game, rpc: Rc<SurfpoolRpc>, wallet: String) {
	let local = local();
	local.checking.set(true);
	local.failure.set(None);
	platform::spawn(async move {
		let outcome = async {
			let receipt = faucet(game, &rpc).receipt_for(&wallet).await?;
			rpc.health().await?;
			let genesis = rpc.genesis_hash().await?;
			let balance = rpc.balance(&wallet).await?;
			Ok::<_, crate::simnet::SurfpoolError>((receipt, genesis, balance))
		}
		.await;
		match outcome {
			Ok((receipt, genesis, balance)) => {
				local.healthy.set(Some(true));
				// A restarted Surfpool has a new genesis and has forgotten
				// the old airdrop, so the faucet is offered again.
				local
					.receipt
					.set(receipt.filter(|receipt| receipt.genesis == genesis));
				local.genesis.set(Some(genesis));
				local.balance.set(Some(balance));
			}
			Err(error) => {
				local.healthy.set(Some(false));
				local.failure.set(Some(error.detail));
			}
		}
		local.checking.set(false);
	});
}

fn fund(game: Game, rpc: Rc<SurfpoolRpc>, wallet: String) {
	let local = local();
	local.airdropping.set(true);
	local.failure.set(None);
	platform::spawn(async move {
		match faucet(game, &rpc).fund(&wallet).await {
			Ok(receipt) => {
				local.receipt.set(Some(receipt));
				check(game, rpc, wallet);
			}
			Err(error) => local.failure.set(Some(error.detail)),
		}
		local.airdropping.set(false);
	});
}

/// The development validator beside the simnet: a real RPC to check, and a
/// faucet that pays the burner wallet there without touching the game.
fn surfpool_panel(game: Game, rpc: &Rc<SurfpoolRpc>, wallet: &str) -> Element {
	let words = crate::app::messages();
	let local = local();
	if local.wallet.get_untracked() != wallet {
		local.wallet.set(wallet.to_owned());
		local.receipt.set(None);
		local.balance.set(None);
		check(game, rpc.clone(), wallet.to_owned());
	}
	let status = if local.checking.get() {
		words.simnet_local_rpc_checking()
	} else if local.healthy.get() == Some(true) {
		words.simnet_local_rpc_healthy()
	} else {
		words.simnet_local_rpc_unreachable()
	};

	let mut panel = View()
		.class("w-full gap-2 pt-2")
		.test_id("simnet-local-rpc")
		.child(SectionHeading::new(words.simnet_local_rpc()).view())
		.child(aside(words.simnet_local_rpc_body()))
		.child(address_row(
			words.simnet_local_rpc_endpoint(),
			rpc.endpoint().to_owned(),
			Surface::Vigil,
		))
		.child(StatRow::new(words.simnet_local_rpc_health(), status).view());
	if let Some(genesis) = local.genesis.get() {
		panel = panel.child(address_row(
			words.simnet_local_rpc_genesis(),
			genesis,
			Surface::Vigil,
		));
	}
	if let Some(lamports) = local.balance.get() {
		panel = panel.child(
			StatRow::new(
				words.simnet_local_rpc_balance(),
				words.common_sol(&sol_amount(lamports as i64)),
			)
			.view(),
		);
	}
	panel = panel.child(aside(words.simnet_local_rpc_airdrop_body()));
	let receipt = local.receipt.get();
	if let Some(paid) = &receipt {
		panel = panel.child(address_row(
			words.simnet_local_rpc_signature(),
			paid.signature.clone(),
			Surface::Vigil,
		));
	}
	if let Some(detail) = local.failure.get() {
		panel = panel.child(
			Slip::new(words.simnet_local_rpc_failure(&detail))
				.torn()
				.full_width()
				.test_id("simnet-local-rpc-failure")
				.view(),
		);
	}

	let check_button =
		Secondary::new(words.simnet_local_rpc_check()).test_id("simnet-local-rpc-check");
	let check_button = if local.checking.get() {
		check_button.state(State::Busy).print()
	} else {
		let wallet = wallet.to_owned();
		check_button.on_press(move || {
			if let Some(rpc) = game.surfpool() {
				check(game, rpc, wallet.clone());
			}
		})
	};
	let airdrop_label = match &receipt {
		None => words.simnet_local_rpc_airdrop(&sol_amount(SurfpoolFaucet::LAMPORTS as i64)),
		Some(paid) if paid.confirmed => words.simnet_local_rpc_airdropped().to_owned(),
		Some(_) => words.simnet_local_rpc_check().to_owned(),
	};
	let mut airdrop = Secondary::new(airdrop_label).test_id("simnet-local-rpc-airdrop");
	if let Some(paid) = &receipt {
		airdrop = airdrop.detail(short_address(&paid.signature));
	}
	let airdrop = if local.airdropping.get() {
		airdrop.state(State::Busy).print()
	} else if receipt.as_ref().is_some_and(|paid| paid.confirmed) {
		airdrop.state(State::Disabled).print()
	} else {
		let wallet = wallet.to_owned();
		airdrop.on_press(move || {
			if let Some(rpc) = game.surfpool() {
				fund(game, rpc, wallet.clone());
			}
		})
	};
	panel.child(
		View()
			.class("w-full gap-2 pt-2")
			.child(check_button)
			.child(airdrop),
	)
}
