//! Guest projects from other chains are practice skins only: they borrow an
//! existing Reapers creature and never become market items or rewards.

use std::collections::BTreeSet;

use reapers_rules::Gait;
use reapers_rules::GuestProject;
use reapers_rules::Nft;
use reapers_rules::NftCollection;
use reapers_rules::Rarity;
use reapers_rules::Vessel;
use reapers_rules::market_listings;

#[test]
fn the_catalogue_names_each_project_chain_and_host_creature() {
	assert_eq!(
		GuestProject::ALL,
		[GuestProject::MekaVerse, GuestProject::Chikn]
	);
	assert_eq!(GuestProject::MekaVerse.title(), "MekaVerse");
	assert_eq!(GuestProject::Chikn.title(), "Chikn");
	assert_eq!(GuestProject::MekaVerse.chain(), "Ethereum");
	assert_eq!(GuestProject::Chikn.chain(), "Avalanche");

	for project in GuestProject::ALL {
		let expected = match project {
			GuestProject::MekaVerse => NftCollection::Solarians,
			GuestProject::Chikn => NftCollection::Thugbirdz,
		};
		assert_eq!(project.skin(7).collection, expected);
	}
}

#[test]
fn a_guest_skin_wears_its_hosts_body_and_gait() {
	let robot = GuestProject::MekaVerse.skin(0);
	let bird = GuestProject::Chikn.skin(0);

	assert_eq!(robot.collection.vessel(), Vessel::Robot);
	assert_eq!(robot.collection.vessel().gait(), Gait::Ground);
	assert_eq!(bird.collection.vessel(), Vessel::Bird);
	assert_eq!(bird.collection.vessel().gait(), Gait::Air);
}

#[test]
fn practice_difficulty_stays_common_or_uncommon_and_reaches_both() {
	for project in GuestProject::ALL {
		let mut rarities = BTreeSet::new();
		for seed in 0..128 {
			let rarity = project.skin(seed).rarity();
			assert!(
				matches!(rarity, Rarity::Common | Rarity::Uncommon),
				"{} reached {rarity:?} at seed {seed}",
				project.title()
			);
			rarities.insert(rarity);
		}
		assert_eq!(
			rarities,
			BTreeSet::from([Rarity::Common, Rarity::Uncommon]),
			"{} must offer both practice tiers",
			project.title()
		);
	}
}

#[test]
fn a_guest_skin_is_stable_from_its_seed() {
	for project in GuestProject::ALL {
		for seed in [i64::MIN, -1, 0, 1, 42, i64::MAX] {
			assert_eq!(project.skin(seed), project.skin(seed));
		}

		let serials = (0..32)
			.map(|seed| project.skin(seed).serial)
			.collect::<BTreeSet<_>>();
		assert!(
			serials.len() > 1,
			"{} has only one possible skin",
			project.title()
		);
	}
}

#[test]
fn guest_identity_never_becomes_an_nft_id() {
	let listings = market_listings();

	for project in GuestProject::ALL {
		assert!(NftCollection::from_name(project.name()).is_none());
		assert!(Nft::parse(&format!("{}:1", project.name())).is_err());

		let skin = project.skin(5);
		assert!(
			listings.contains(&skin),
			"a guest skin is an existing market item"
		);
		assert_ne!(skin.collection.name(), project.name());
		assert_eq!(Nft::parse(&skin.id()).unwrap(), skin);
	}
}
