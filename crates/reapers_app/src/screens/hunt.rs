//! A hunt, as the books see it: the brief it is played from, the keeper's
//! verdict when it ends, and what it came to — settled and presented on the
//! dark vigil page with Second Ink marks, stamps, slips, and pinned CTAs.
//!
//! The hunt itself is [`hunt_view`], the seam the camera and the 3D husk
//! plug into. This screen gives it a brief and settles what it reports.

use std::sync::Arc;

use leptoskit::native::Live;
use leptoskit::prelude::*;
use reapers_rules::Art;
use reapers_rules::EscapeCause;
use reapers_rules::GuestProject;
use reapers_rules::HuntEnd;
use reapers_rules::HuntLoadout;
use reapers_rules::HuntLog;
use reapers_rules::HuntOutcome;
use reapers_rules::PlayerState;
use reapers_rules::Rarity;
use reapers_rules::Refusal;
use reapers_rules::SoulPath;
use reapers_rules::SoulRules;
use reapers_rules::market_listings;

use super::back_or_home;
use crate::backend::KeeperKind;
use crate::l10n::Messages as _;
use crate::lookups::art_name;
use crate::lookups::feeding_name;
use crate::lookups::gift_name;
use crate::lookups::grade_name;
use crate::lookups::refusal_message;
use crate::lookups::soul_path_name;
use crate::platform;
use crate::seams::HuntBrief;
use crate::seams::HuntReward;
use crate::seams::HuntViewProps;
use crate::seams::HuskPortraitProps;
use crate::seams::hunt_view;
use crate::seams::husk_portrait;
use crate::sound::Score;
use crate::state::Game;
use crate::theme::ASH;
use crate::theme::PAPER;
use crate::theme::Step;
use crate::theme::class;
use crate::theme::roman_numeral;
use crate::theme::seed_for;
use crate::theme::space;
use crate::ui::aside;
use crate::ui::fitted_title;
use crate::ui::kit::ErrorPage;
use crate::ui::kit::LoadingNotice;
use crate::ui::kit::Primary;
use crate::ui::kit::Quiet;
use crate::ui::kit::Slip;
use crate::ui::kit::StatRow;
use crate::ui::kit::measure;
use crate::ui::kit::stamp;
use crate::ui::label;
use crate::ui::light;
use crate::ui::wound_words;

/// Where a hunt has got to.
#[derive(Clone, Debug, PartialEq)]
enum Stage {
	/// Being fought, from this brief.
	Fighting(HuntBrief),
	/// Over, and with the keeper.
	Settling(HuntBrief),
	/// Over, but the keeper did not settle it: keeps the recorded log so the
	/// player can retry without fighting again.
	SettleFailed(HuntBrief, Box<HuntLog>, HuntOutcome),
	/// What it came to.
	Done(HuntBrief, HuntReward),
}

fn stage() -> RwSignal<Option<Stage>> {
	thread_local! {
		static STAGE: RwSignal<Option<Stage>> = crate::ui::lasting(|| RwSignal::new(None));
	}
	STAGE.with(|stage| *stage)
}

const fn brief_of(stage: &Stage) -> &HuntBrief {
	match stage {
		Stage::Fighting(brief)
		| Stage::Settling(brief)
		| Stage::SettleFailed(brief, ..)
		| Stage::Done(brief, _) => brief,
	}
}

/// The hunt for the loose husk `sighting_id`.
pub fn page(sighting_id: i64) -> Element {
	let game = Game::get();
	let words = crate::app::messages();
	let stage = stage();
	let current = stage.get();
	if let Some(current) =
		current.filter(|current| brief_of(current).sighting_id == Some(sighting_id))
	{
		return show(game, &current);
	}
	let Some(player) = game.player() else {
		return LoadingNotice::new(words.common_loading(), light()).view();
	};
	let Some(sighting) = player
		.sightings()
		.iter()
		.find(|sighting| sighting.id == sighting_id)
		.copied()
	else {
		return ErrorPage::new(
			words.common_refused_title(),
			refusal_message(words, Refusal::UnknownSighting),
			words.common_back(),
			light(),
		)
		.on_action(back_or_home);
	};
	let brief = HuntBrief {
		nft: sighting.nft,
		seed: sighting.seed,
		loadout: player.loadout(),
		sighting_id: Some(sighting.id),
		guest: None,
	};
	stage.set(Some(Stage::Fighting(brief)));
	show(game, &Stage::Fighting(brief))
}

/// A practice hunt: a stray husk, the reaper's own strength, and nothing
/// gained or lost. A guest project is the same hunt wearing an existing
/// Reapers creature, with the guest's own name.
pub fn practice() -> Element {
	let game = Game::get();
	let stage = stage();
	if let Some(current) = stage
		.get()
		.filter(|current| brief_of(current).is_practice())
	{
		return show(game, &current);
	}
	let brief = stray(game.player().as_ref(), None);
	stage.set(Some(Stage::Fighting(brief)));
	show(game, &Stage::Fighting(brief))
}

/// A practice seed: a practice decides nothing, so it needs no secure dice.
fn practice_seed() -> i64 {
	reapers_rules::mix_seed(&[platform::now().micros(), 0x5EED]) & 0xFFFF_FFFF
}

/// The reaper's own strength in a practice, or the borrowed loadout before
/// the oath.
fn practice_loadout(player: Option<&PlayerState>) -> HuntLoadout {
	player
		.filter(|player| player.oath_taken())
		.map_or(HuntLoadout::BORROWED, PlayerState::loadout)
}

/// A stray for a practice hunt, drawn from the time: a practice decides
/// nothing, so it needs no secure dice. `guest` chooses a cross-chain
/// stand-in instead of a random stray, and never changes the books.
fn stray(player: Option<&PlayerState>, guest: Option<GuestProject>) -> HuntBrief {
	let seed = practice_seed();
	let nft = if let Some(project) = guest {
		project.skin(seed)
	} else {
		let strays: Vec<_> = market_listings()
			.into_iter()
			.filter(|nft| nft.rarity() <= Rarity::Uncommon)
			.collect();
		strays[(seed.unsigned_abs() as usize) % strays.len()]
	};
	HuntBrief {
		nft,
		seed,
		loadout: practice_loadout(player),
		sighting_id: None,
		guest,
	}
}

/// The next round of the same practice: the same opponent and appearance,
/// with a fresh seed. A practice never names a sighting, so nothing it does
/// reaches the keeper.
fn again(player: Option<&PlayerState>, previous: HuntBrief) -> HuntBrief {
	HuntBrief {
		nft: previous.nft,
		seed: practice_seed(),
		loadout: practice_loadout(player),
		sighting_id: None,
		guest: previous.guest,
	}
}

fn show(game: Game, current: &Stage) -> Element {
	game.play(Score::Hunt);
	match *current {
		Stage::Fighting(brief) => {
			let on_difficulty = game
				.flags
				.testing_difficulty()
				.then(|| Arc::new(move || game.cycle_difficulty()) as Arc<dyn Fn() + Send + Sync>);
			// A practice may change opponent at its threshold. The new brief
			// makes the hunt view start a fresh practice state; no camera is
			// opened until the player raises the blade.
			let on_practice = brief.is_practice().then(|| {
				Arc::new(move |guest: Option<GuestProject>| {
					let next = stray(game.player().as_ref(), guest);
					self::stage().set(Some(Stage::Fighting(next)));
				}) as Arc<dyn Fn(Option<GuestProject>) + Send + Sync>
			});
			let props = HuntViewProps {
				brief,
				difficulty: game.difficulty.get(),
				autoplay: game.flags.autoplay,
				on_finished: Arc::new(move |log, outcome| settle(game, brief, log, outcome)),
				on_difficulty,
				on_practice,
			};
			// With REAPERS_AUTOPLAY the rules' simulated player fights
			// through the same view, and it reports as a player would.
			hunt_view(&props)
		}
		Stage::Settling(_) => {
			LoadingNotice::new(crate::app::messages().common_loading(), light()).view()
		}
		Stage::SettleFailed(brief, ref log, outcome) => {
			settle_failed(game, brief, (**log).clone(), outcome)
		}
		Stage::Done(ref brief, ref reward) => result(game, brief, reward),
	}
}

/// Offers to re-submit a finished hunt's recorded log when settlement fails
/// (for example on a transient network outage), or to leave without losing
/// control of the screen.
fn settle_failed(game: Game, brief: HuntBrief, log: HuntLog, outcome: HuntOutcome) -> Element {
	let words = crate::app::messages();
	let spot = light();
	View()
		.class(format!(
			"flex-1 min-h-screen w-full justify-center px-[{}px] py-8 {}",
			space::MARGIN,
			class::VIGIL_BG
		))
		.test_id("hunt-settle-failed")
		.child(
			View()
				.class(format!(
					"w-full max-w-[{}px] self-center gap-4",
					space::COLUMN
				))
				.child(fitted_title(
					words.hunt_settle_failed_title(),
					measure(),
					Step::S6,
					PAPER,
				))
				.child(
					Slip::new(words.hunt_settle_failed_body())
						.torn()
						.full_width()
						.view(),
				)
				.child(
					View().class("w-full gap-3 pt-2").child(
						Primary::new(words.common_retry(), spot)
							.test_id("hunt-settle-retry")
							.on_press(move || settle(game, brief, log.clone(), outcome)),
					),
				)
				.child(
					Quiet::new(words.hunt_leave())
						.test_id("hunt-leave")
						.on_press(move || leave(game)),
				),
		)
}

/// Hands a finished hunt to the keeper, which judges it by replaying the
/// log, and keeps what it says.
fn settle(game: Game, brief: HuntBrief, log: HuntLog, outcome: HuntOutcome) {
	let stage = stage();
	let Some(sighting_id) = brief.sighting_id else {
		stage.set(Some(Stage::Done(brief, HuntReward::practice(outcome))));
		return;
	};
	let Some(before) = game.player() else {
		return;
	};
	stage.set(Some(Stage::Settling(brief)));
	let art = Art::carried_by(brief.nft.collection.vessel());
	let retry_log = log.clone();
	game.attempt(
		move |keeper| async move { keeper.settle_hunt(sighting_id, &log).await },
		move |settlement| {
			let Some(settlement) = settlement else {
				stage.set(Some(Stage::SettleFailed(
					brief,
					Box::new(retry_log),
					outcome,
				)));
				return;
			};
			let after = &settlement.state;
			let signed = settlement.outcome.absorbed()
				&& after
					.active_reaper()
					.and_then(|reaper| reaper.codex().last())
					.is_some_and(|entry| entry.signature.is_some());
			let rank_of = |player: &PlayerState, art: Option<Art>| {
				art.zip(player.active_reaper())
					.map_or(0, |(art, reaper)| reaper.art_rank(art))
			};
			let reward = HuntReward {
				outcome: settlement.outcome,
				xp: settlement.xp,
				anima: settlement.anima,
				feeding: settlement.feeding,
				signed,
				level_before: before.level(),
				level_after: after.level(),
				gift: before.active_reaper().map(|reaper| reaper.soul().gift),
				soul_rank_before: before
					.active_reaper()
					.map_or(0, reapers_rules::ReaperState::soul_rank),
				soul_rank_after: after
					.active_reaper()
					.map_or(0, reapers_rules::ReaperState::soul_rank),
				art,
				art_rank_before: rank_of(&before, art),
				art_rank_after: rank_of(after, art),
			};
			game.books.set(crate::state::Books::Open(settlement.state));
			stage.set(Some(Stage::Done(brief, reward)));
		},
	);
}

/// Leaves the hunt, and forgets it, so the next is fought afresh.
pub fn leave(game: Game) {
	crate::hunt::view::clear();
	stage().set(None);
	game.play(Score::Sanctum);
	back_or_home();
}

/// What the hunt came to, on the vigil page with a pinned primary CTA and
/// a celebratory level stamp when the reaper advances.
fn result(game: Game, brief: &HuntBrief, reward: &HuntReward) -> Element {
	let words = crate::app::messages();
	let spot = light();
	let outcome = reward.outcome;
	let (title, detail) = match outcome.end {
		HuntEnd::Absorbed(grade) => {
			(
				grade_name(words, grade).to_owned(),
				if brief.is_guest() {
					words.hunt_practice_guest_done().to_owned()
				} else if brief.is_practice() {
					words.hunt_practice_done().to_owned()
				} else {
					words.hunt_absorbed(&brief.title(words))
				},
			)
		}
		HuntEnd::Escaped(cause) => {
			(
				words.hunt_escaped_title().to_owned(),
				match cause {
					EscapeCause::Resolve => words.hunt_escaped_resolve(),
					EscapeCause::Time => words.hunt_escaped_time(),
					EscapeCause::Lapsed => words.hunt_escaped_lapsed(),
				}
				.to_owned(),
			)
		}
	};
	let absorbed = outcome.absorbed();

	let mut column = View().class(format!(
		"w-full max-w-[{}px] self-center px-[{}px] pt-safe-offset-6 pb-6 gap-3",
		space::COLUMN_OUTER,
		space::MARGIN
	));
	if (absorbed && !brief.is_practice()) || brief.is_guest() {
		let spent = absorbed && !brief.is_practice();
		column = column.child(View().class("pb-2").aria_hidden(true).child(husk_portrait(
			HuskPortraitProps {
				nft: brief.nft,
				size: 160,
				spent,
			},
		)));
	}
	let overline = if absorbed {
		label(words.hunt_captured_label(), Step::S2.size(), ASH)
	} else {
		wound_words(
			label(words.hunt_lost_label(), Step::S2.size(), PAPER),
			Step::S2.size(),
		)
	};
	let title_room = if reward.levelled_up() {
		(measure() - 88.0).max(160.0)
	} else {
		measure()
	};
	let mut header = View()
		.class("w-full flex-row items-center justify-between gap-3")
		.child(
			View()
				.class("flex-1 min-w-0 gap-2")
				.child(overline)
				.child(fitted_title(&title, title_room, Step::S7, PAPER).test_id("hunt-result")),
		);
	if reward.levelled_up() {
		header = header.child(stamp(
			&roman_numeral(reward.level_after),
			spot,
			seed_for("hunt-level-up"),
		));
	}
	column = column.child(header).child(aside(detail));
	if let Some(project) = brief.guest {
		column = column.child(
			aside(words.hunt_practice_guest_identity(
				project.title(),
				project.chain(),
				brief.kind(words).unwrap_or_default(),
			))
			.test_id("hunt-practice-identity"),
		);
	}

	if brief.is_practice() {
		column = column.child(
			View()
				.class("w-full pt-2")
				.child(
					StatRow::new(words.hunt_practice_holds(), outcome.deeds.holds.to_string())
						.view(),
				)
				.child(
					StatRow::new(
						words.hunt_practice_parries(),
						outcome.deeds.parries.to_string(),
					)
					.view(),
				)
				.child(
					StatRow::new(
						words.hunt_practice_cadence(),
						outcome.deeds.max_cadence.to_string(),
					)
					.unruled()
					.view(),
				),
		);
	}
	if reward.xp > 0 {
		let mut stats = View()
			.class("w-full pt-2")
			.child(StatRow::new(words.common_experience(), format!("+{}", reward.xp)).view())
			.child(StatRow::new(words.common_anima(), format!("+{}", reward.anima)).view());
		if let Some(feeding) = reward.feeding {
			stats = stats
				.child(StatRow::new(words.hunt_feeding(), feeding_name(words, feeding)).view())
				.child(
					StatRow::new(
						words.hunt_receipt(),
						if !reward.signed {
							words.hunt_receipt_unsigned()
						} else if game.keeper_kind.get() == Some(KeeperKind::Simnet) {
							words.hunt_receipt_simnet()
						} else if game.cluster().is_some()
							&& game.ledger.get().iter().rev().any(|transaction| {
								transaction.instruction == crate::simnet::SimnetInstruction::Burn
									&& transaction.nft == Some(brief.nft)
							}) {
							words.hunt_receipt_cluster()
						} else {
							words.hunt_receipt_signed()
						},
					)
					.view(),
				);
		}
		if outcome.ambushed {
			stats =
				stats.child(StatRow::new(words.hunt_ambush(), words.hunt_ambush_bonus()).view());
		}
		if reward.levelled_up() {
			stats = stats.child(
				StatRow::new(words.common_level(), roman_numeral(reward.level_after))
					.unruled()
					.view(),
			);
		}
		column = column.child(stats);

		if let Some(gift) = reward.gift
			&& reward.soul_rank_after > reward.soul_rank_before
		{
			column = column.child(
				Slip::new(words.soul_rank_earned(gift_name(words, gift), reward.soul_rank_after))
					.full_width()
					.view()
					.aria_live(Live::Polite),
			);
		}
		if let Some(art) = reward.art
			&& reward.art_rank_after > reward.art_rank_before
		{
			let learned = if reward.art_rank_before == 0 {
				words.hunt_art_learned(art_name(words, art))
			} else {
				words.hunt_art_deepened(art_name(words, art), reward.art_rank_after)
			};
			column = column.child(
				Slip::new(learned)
					.full_width()
					.test_id("hunt-art-learned")
					.view()
					.aria_live(Live::Polite),
			);
		}
		let mut paths = Vec::new();
		if outcome.ambushed {
			paths.push(soul_path_name(words, SoulPath::Unseen));
		}
		if outcome.deeds.holds > 0 {
			paths.push(soul_path_name(words, SoulPath::Stillness));
		}
		if outcome.deeds.max_cadence >= SoulRules::CADENCE_FOR_MARK {
			paths.push(soul_path_name(words, SoulPath::Rhythm));
		}
		if !paths.is_empty() {
			column = column.child(aside(words.soul_deeds_earned(&paths.join(", "))));
		}
	}

	let previous = *brief;
	let again_label = match brief.guest {
		Some(project) => words.hunt_practice_guest_again(project.title(), project.chain()),
		None => words.hunt_practice_again().to_owned(),
	};
	let footer = if brief.is_practice() {
		View()
			.class(format!(
				"w-full max-w-[{}px] self-center shrink-0 px-[{}px] pt-2 pb-safe-offset-4 gap-2",
				space::COLUMN_OUTER,
				space::MARGIN
			))
			.child(
				Primary::new(again_label, spot)
					.test_id("hunt-practice-again")
					.on_press(move || {
						let next = again(game.player().as_ref(), previous);
						stage().set(Some(Stage::Fighting(next)));
					}),
			)
			.child(
				Quiet::new(words.hunt_leave())
					.test_id("hunt-leave")
					.on_press(move || leave(game)),
			)
	} else {
		View()
			.class(format!(
				"w-full max-w-[{}px] self-center shrink-0 px-[{}px] pt-2 pb-safe-offset-4",
				space::COLUMN_OUTER,
				space::MARGIN
			))
			.child(
				Primary::new(words.hunt_leave(), spot)
					.test_id("hunt-leave")
					.on_press(move || leave(game)),
			)
	};

	View()
		.class(format!("flex-1 min-h-screen w-full {}", class::VIGIL_BG))
		.child(ScrollView().class("flex-1 w-full").child(column))
		.child(footer)
}

#[cfg(test)]
mod tests {
	use reapers_rules::Gait;
	use reapers_rules::NftCollection;

	use super::*;

	#[test]
	fn an_ordinary_practice_keeps_the_random_stray_default() {
		let brief = stray(None, None);

		assert!(brief.is_practice());
		assert!(!brief.is_guest());
		assert_eq!(brief.guest, None);
		assert_eq!(brief.sighting_id, None);
		assert!(brief.nft.rarity() <= Rarity::Uncommon);
		assert_eq!(brief.loadout, HuntLoadout::BORROWED);
	}

	#[test]
	fn a_guest_practice_names_its_project_and_wears_its_host_creature() {
		for project in GuestProject::ALL {
			let brief = stray(None, Some(project));
			let collection = match project {
				GuestProject::MekaVerse => NftCollection::Solarians,
				GuestProject::Chikn => NftCollection::Thugbirdz,
			};

			assert_eq!(brief.guest, Some(project));
			assert!(brief.is_practice());
			assert!(brief.is_guest());
			assert_eq!(
				brief.sighting_id, None,
				"a guest practice never reaches the keeper"
			);
			assert_eq!(brief.nft.collection, collection);
			assert!(
				matches!(
					brief.nft.collection.vessel().gait(),
					Gait::Ground | Gait::Air
				),
				"a guest fights a real ground or air husk"
			);
			assert_eq!(
				brief.loadout,
				HuntLoadout::BORROWED,
				"before the oath a practice is fought with the borrowed loadout"
			);
		}
	}

	#[test]
	fn a_guest_rematch_keeps_the_project_and_the_appearance_it_faces() {
		for project in GuestProject::ALL {
			let first = stray(None, Some(project));
			let next = again(None, first);

			assert_eq!(next.guest, Some(project));
			assert_eq!(next.nft, first.nft, "the same stand-in comes back");
			assert_eq!(next.sighting_id, None);
			assert_eq!(next.loadout, first.loadout);
		}
	}

	#[test]
	fn the_ground_and_air_guests_keep_their_own_gait() {
		let ground = stray(None, Some(GuestProject::MekaVerse));
		let air = stray(None, Some(GuestProject::Chikn));

		assert_eq!(ground.nft.collection.vessel().gait(), Gait::Ground);
		assert_eq!(air.nft.collection.vessel().gait(), Gait::Air);
	}
}
