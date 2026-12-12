//! One hunt, from the sigil that draws the husk out to the reap.

use std::sync::Arc;

use leptoskit::prelude::*;
use reapers_rules::Art;
use reapers_rules::Difficulty;
use reapers_rules::Feeding;
use reapers_rules::GuestProject;
use reapers_rules::HuntBot;
use reapers_rules::HuntLoadout;
use reapers_rules::HuntLog;
use reapers_rules::HuntOutcome;
use reapers_rules::HuntPlan;
use reapers_rules::HuntSim;
use reapers_rules::HuntStats;
use reapers_rules::Nft;
use reapers_rules::ReaperGift;

use crate::l10n::Messages;

/// What a hunt is played from: the Flutter `HuntBrief`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HuntBrief {
	/// The husk.
	pub nft: Nft,
	/// The seed of every hunt for this husk: where it hides, how it moves,
	/// when it shrieks, and the shape of its sigil.
	pub seed: i64,
	/// The reaper's strength, weapon and gifts as the rules read them.
	pub loadout: HuntLoadout,
	/// The loose husk being hunted, or `None` for a practice hunt that leaves
	/// the books alone.
	pub sighting_id: Option<i64>,
	/// The off-market project a guest practice wears: its name and chain
	/// are the hunt's, and its [`skin`](GuestProject::skin) is only the
	/// existing Reapers creature that fights. `None` for an ordinary stray
	/// and for every sighted husk, which keeps its collection's name.
	pub guest: Option<GuestProject>,
}

impl HuntBrief {
	pub const fn is_practice(&self) -> bool {
		self.sighting_id.is_none()
	}

	/// Whether this practice is named for a guest project rather than for
	/// the Reapers collection whose creature stands in for it.
	pub const fn is_guest(&self) -> bool {
		self.guest.is_some()
	}

	/// The name the hunt shows: a guest's own project and chain, never the
	/// Solana collection whose creature dresses it. Every other hunt keeps
	/// the husk's title.
	pub fn title(&self, words: &dyn Messages) -> String {
		self.guest.map_or_else(
			|| self.nft.title(),
			|project| words.hunt_practice_guest_name(project.title(), project.chain()),
		)
	}

	/// What a guest's borrowed creature is, in the player's words: a ground
	/// robot or an aerial bird, never the host collection's name.
	pub fn kind(&self, words: &dyn Messages) -> Option<&'static str> {
		self.guest.map(|project| Self::kind_of(words, project))
	}

	/// What `project`'s borrowed creature is, in the player's words.
	pub fn kind_of(words: &dyn Messages, project: GuestProject) -> &'static str {
		match project {
			GuestProject::MekaVerse => words.hunt_practice_kind_ground(),
			GuestProject::Chikn => words.hunt_practice_kind_air(),
		}
	}
}

/// What a finished hunt came to, as the keeper of the books judged it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HuntReward {
	/// The verdict: the keeper's, which is the one that counts if it ever
	/// differs from what the device saw.
	pub outcome: HuntOutcome,
	pub xp: i64,
	pub anima: i64,
	/// How well the reaper fed, or `None` when it fed on nothing.
	pub feeding: Option<Feeding>,
	/// Whether the keeper signed a receipt for the absorption.
	pub signed: bool,
	pub level_before: i64,
	pub level_after: i64,
	pub gift: Option<ReaperGift>,
	pub soul_rank_before: i64,
	pub soul_rank_after: i64,
	/// The art the husk carried, and how deep the reaper knew it before and
	/// after: absorbing a husk is how an art is learned.
	pub art: Option<Art>,
	pub art_rank_before: i64,
	pub art_rank_after: i64,
}

impl HuntReward {
	/// A practice hunt: the device's own verdict, and nothing changes hands.
	pub const fn practice(outcome: HuntOutcome) -> Self {
		Self {
			outcome,
			xp: 0,
			anima: 0,
			feeding: None,
			signed: false,
			level_before: 0,
			level_after: 0,
			gift: None,
			soul_rank_before: 0,
			soul_rank_after: 0,
			art: None,
			art_rank_before: 0,
			art_rank_after: 0,
		}
	}

	pub const fn levelled_up(&self) -> bool {
		self.level_after > self.level_before
	}
}

/// Everything the hunt's view is given: the Flutter `HuntScreen`'s
/// constructor, with the books' half (settling) left to the route.
///
/// The view owns the hunt from the threshold to the last tick. It builds
/// the `HuntSim` from `brief` (`HuntSim::new` with the room's `HuntPlan`,
/// at `difficulty`), feeds it a `HuntInput` every tick from the camera and
/// the pose, records each into a `HuntLog`, and when the sim ends calls
/// `on_finished` once with the log and the outcome it saw. The route
/// settles that with the keeper and shows the result; the view draws
/// nothing after it. `on_leave` walks away before the end, which a hunt
/// for a loose husk does not record.
#[derive(Clone)]
pub struct HuntViewProps {
	pub brief: HuntBrief,
	pub difficulty: Difficulty,
	/// Whether a simulated player fights (`REAPERS_AUTOPLAY`).
	pub autoplay: bool,
	pub on_finished: Arc<dyn Fn(HuntLog, HuntOutcome) + Send + Sync>,
	/// Moves on to the next testing difficulty, in a build that has one.
	pub on_difficulty: Option<Arc<dyn Fn() + Send + Sync>>,
	/// Chooses a practice's opponent: a guest project's stand-in, or an
	/// ordinary stray. `None` for a sighted hunt, which has no such choice.
	pub on_practice: Option<Arc<dyn Fn(Option<GuestProject>) + Send + Sync>>,
}

/// The rules' own careful player, fighting `brief` in the open at
/// `difficulty`: the log a hunt would record, and the outcome it saw.
pub fn autoplay_log(brief: &HuntBrief, difficulty: Difficulty) -> Option<(HuntLog, HuntOutcome)> {
	let stats = HuntStats::derive(&brief.loadout, 1.0).ok()?;
	let vessel = brief.nft.collection.vessel();
	let mut sim = HuntSim::new(
		brief.seed,
		vessel,
		brief.nft.rarity(),
		brief.nft.rarity().ward(),
		&stats,
		HuntPlan::OPEN,
		difficulty,
	)
	.ok()?;
	let mut bot = HuntBot::careful(&sim);
	let outcome = bot.play(&mut sim)?;
	Some((
		HuntLog {
			inputs: bot.recorded,
			plan: HuntPlan::OPEN,
			difficulty,
			rules: reapers_rules::HuntLogRules::Current,
		},
		outcome,
	))
}

/// The hunt: the threshold, then the husk's sigil traced over the room
/// while it is read, then the fight, drawn by `leptoskit_3d` over the veil
/// (or the camera's picture, where the host draws it), with the platform's
/// pose from `leptoskit_xr` where it has one and a dragging finger where it
/// does not. With `autoplay`, the rules' own simulated player fights
/// through the very same view. It calls `on_finished` once, when the husk
/// has come apart, with the log the keeper replays.
pub fn hunt_view(props: &HuntViewProps) -> Element {
	crate::hunt::view::hunt_view(props)
}

#[cfg(test)]
mod tests {
	use reapers_rules::Gait;
	use reapers_rules::GuestProject;
	use reapers_rules::HuntLoadout;
	use reapers_rules::market_listings;

	use super::HuntBrief;
	use crate::l10n::En;

	fn guest(project: GuestProject) -> HuntBrief {
		HuntBrief {
			nft: project.skin(11),
			seed: 11,
			loadout: HuntLoadout::BORROWED,
			sighting_id: None,
			guest: Some(project),
		}
	}

	#[test]
	fn a_guest_practice_is_named_for_its_project_and_chain_not_its_skin() {
		for project in GuestProject::ALL {
			let brief = guest(project);
			let title = brief.title(&En);

			assert_eq!(
				title,
				format!("{} · {}", project.title(), project.chain()),
				"the guest's own name carries its chain"
			);
			assert!(
				!title.contains(brief.nft.collection.title()),
				"the borrowed Solana skin is never named to the player: {title}"
			);
			assert!(brief.is_practice());
			assert!(brief.is_guest());
			assert_eq!(brief.sighting_id, None);
		}
	}

	#[test]
	fn a_guest_practice_keeps_the_borrowed_creatures_gait_and_kind() {
		let ground = guest(GuestProject::MekaVerse);
		let air = guest(GuestProject::Chikn);

		assert_eq!(ground.nft.collection.vessel().gait(), Gait::Ground);
		assert_eq!(air.nft.collection.vessel().gait(), Gait::Air);
		assert_eq!(ground.kind(&En), Some("ground robot"));
		assert_eq!(air.kind(&En), Some("aerial bird"));
	}

	#[test]
	fn an_ordinary_practice_still_faces_a_stray_with_no_guest_identity() {
		let stray = HuntBrief {
			nft: market_listings()[0],
			seed: 3,
			loadout: HuntLoadout::BORROWED,
			sighting_id: None,
			guest: None,
		};

		assert!(stray.is_practice());
		assert!(!stray.is_guest());
		assert_eq!(stray.title(&En), stray.nft.title());
		assert_eq!(stray.kind(&En), None);
	}
}
