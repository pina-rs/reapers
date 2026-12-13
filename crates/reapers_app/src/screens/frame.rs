//! The frame every screen is shown in: the vigil page, the paper slip for
//! each chain or simnet transaction as it lands, any modal sheet laid over
//! the screen, and the arrival that opens the game.

#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use leptoskit::native::Live;
use leptoskit::native::Role;
use leptoskit::prelude::*;

#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use super::simnet;
use super::vault;
use crate::brand::reapers_mark;
use crate::l10n::Messages as _;
#[cfg(any(debug_assertions, test, reapers_cluster))]
use crate::lookups::chain_failure_message;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::lookups::cluster_name;
use crate::lookups::refusal_message;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::lookups::simnet_instruction_name;
use crate::state::Game;
use crate::state::Overlay;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::state::Slip;
use crate::theme::KEY;
use crate::theme::PAPER;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::theme::RAISED;
use crate::theme::Step;
use crate::theme::WOUND;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::theme::motion;
use crate::theme::seed_for;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::theme::short_address;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::theme::sol_amount;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::theme::stroke;
use crate::ui::body;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::ui::figure;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::ui::ink::Mark;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::ui::ink::Plate;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::ui::ink::Recipe;
use crate::ui::kit::PaperSheet;
use crate::ui::kit::Secondary;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::ui::kit::measure;
use crate::ui::kit::steady;
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
use crate::ui::label;
use crate::ui::section_label;
use crate::ui::wound_words;

/// The frame around `children`, the matched route.
pub fn frame(children: &Children) -> Element {
	let game = Game::get();
	let overlay = game.overlay.get();
	let arrived = game.arrived.get();
	let background_inert = overlay.is_some() || !arrived;

	// The frame is exactly the screen's height on the vigil page and each
	// route owns its own scroll container, avoiding nested ScrollViews on
	// 3D stages and AR views while keeping sheets and slips pinned.
	let mut content = View()
		.class("flex-1 w-full overflow-hidden")
		.role(Role::Main)
		.children(children.elements().iter().cloned());
	if background_inert {
		content = content.aria_hidden(true).enabled(false);
	}

	let mut root = View()
		.class("relative w-full h-screen overflow-hidden bg-[#342f33] text-[#ece3cf]")
		.child(content);
	if let Some(overlay) = &overlay {
		root = root.child(overlay_view(game, overlay));
	}
	// The slip sits over everything but the arrival, a sheet included, and
	// lets touches pass through to the controls beneath.
	#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
	if let Some(slip) = game.slip.get() {
		root = root.child(
			View()
				.enabled(false)
				.class("absolute left-0 right-0 top-0 items-center px-[20px] pt-safe-offset-2")
				.child(slip_view(&slip)),
		);
	}
	if !arrived {
		root = root.child(arrival());
	}
	root
}

fn overlay_view(game: Game, overlay: &Overlay) -> Element {
	let words = crate::app::messages();
	match overlay {
		Overlay::Refused(refusal) => {
			notice(
				game,
				words.common_refused_title(),
				refusal_message(words, *refusal),
			)
		}
		Overlay::Unreachable => {
			notice(
				game,
				words.common_failed_title(),
				words.common_unreachable(),
			)
		}
		Overlay::Nft(nft) => vault::nft_sheet(game, *nft),
		#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
		Overlay::Transaction(signature) => simnet::transaction_sheet(game, signature),
		#[cfg(not(any(debug_assertions, test, reapers_simnet, reapers_cluster)))]
		Overlay::Transaction(_) => View(),
		#[cfg(any(debug_assertions, test, reapers_simnet))]
		Overlay::ConfirmReset => simnet::reset_dialog(game),
		#[cfg(not(any(debug_assertions, test, reapers_simnet)))]
		Overlay::ConfirmReset => View(),
		#[cfg(any(debug_assertions, test, reapers_cluster))]
		Overlay::ChainFailed(failure) => {
			notice(
				game,
				words.chain_failed_title(),
				chain_failure_message(words, failure),
			)
		}
		#[cfg(not(any(debug_assertions, test, reapers_cluster)))]
		Overlay::ChainFailed(_) => View(),
	}
}

/// Why a request did not go through, and the way out: a Second Ink paper
/// sheet with a wound heading, key body copy, and a paper-polarity dismiss
/// button.
fn notice(game: Game, title: &str, text: &str) -> Element {
	let words = crate::app::messages();
	PaperSheet::new(
		seed_for(title),
		vec![
			wound_words(
				section_label(title, Step::S2.size(), WOUND),
				Step::S2.size(),
			),
			body(text, Step::S4.size(), KEY),
			View().class("h-1"),
			Secondary::new(words.common_dismiss())
				.on_paper()
				.test_id("refusal-dismiss")
				.on_press(move || game.overlay.set(None)),
		],
	)
	.title(title)
	.test_id("dialog")
	.overlay(move || game.overlay.set(None))
}

/// One transaction, as an opaque paper slip pinned to the top of the
/// screen: key frame, key title, raised figures, and never small spot text.
#[cfg(any(debug_assertions, test, reapers_simnet, reapers_cluster))]
fn slip_view(slip: &Slip) -> Element {
	let words = crate::app::messages();
	let transaction = &slip.transaction;
	let instruction = simnet_instruction_name(words, transaction.instruction);
	let status = if slip.finalized {
		words.simnet_finalized()
	} else {
		words.simnet_confirmed()
	};
	let mut subject = Vec::new();
	if let Some(nft) = transaction.nft {
		subject.push(nft.title());
	}
	if transaction.lamports > 0 {
		subject.push(words.common_sol(&sol_amount(transaction.lamports)));
	}
	let mut detail = vec![status.to_owned(), words.simnet_slot_value(transaction.slot)];
	if transaction.instruction == crate::simnet::SimnetInstruction::Burn {
		detail.push(
			if transaction.receipt_verifies() {
				words.simnet_receipt_passes()
			} else {
				words.simnet_receipt_fails()
			}
			.to_owned(),
		);
	}
	let width = measure();
	let plate = Plate::new(width, 64.0).stroke(
		&Recipe::twice(Mark::frame(width, 64.0, 2.5), seed_for("simnet-slip")),
		KEY,
		stroke::SLIP,
	);
	let header = format!(
		"{} · {instruction}",
		slip.cluster.map_or_else(
			|| words.simnet_overline(),
			|cluster| cluster_name(words, cluster)
		)
	);
	let entrance = if steady() {
		String::new()
	} else {
		format!(
			"starting:translate-y-[-{}px] transition-transform duration-[{}ms] ease-out",
			motion::RISE_PT,
			motion::RISE_MS
		)
	};
	View()
		.class(format!(
			"relative w-full max-w-[520px] flex-row items-center gap-3 px-4 py-3 bg-[#ece3cf] {entrance}"
		))
		.test_id("simnet-slip")
		.aria_live(Live::Polite)
		.child(plate.over())
		.child(
			View()
				.class("flex-1 min-w-0 gap-1")
				.child(label(&header, Step::S1.size(), RAISED))
				.child(body(subject.join(" · "), Step::S3.size(), KEY))
				.child(figure(detail.join(" · "), Step::S2.size(), RAISED)),
		)
		.child(View().class("shrink-0").child(figure(
			short_address(&transaction.signature),
			Step::S2.size(),
			RAISED,
		)))
}

/// The arrival: the mark on the vigil page, and the name beneath it. The
/// game beneath stays inert until it lifts.
fn arrival() -> Element {
	let words = crate::app::messages();
	let title_motion = if steady() {
		""
	} else {
		"starting:opacity-0 transition-opacity duration-[320ms]"
	};
	View()
		.class("absolute inset-0 items-center justify-center gap-6 bg-[#342f33]")
		.accessibility_label(words.app_title())
		.test_id("arrival")
		.child(reapers_mark(288, true))
		.child(
			crate::ui::display_words(words.app_title(), Step::S7.size(), PAPER)
				.class(title_motion)
				.aria_hidden(true),
		)
}
