//! The collections whose dead can be hunted, and the NFTs in them.

use core::fmt;

use serde::Deserialize;
use serde::Deserializer;
use serde::Serialize;
use serde::Serializer;

use crate::error::FormatError;
use crate::hunt::sigil::SigilShape;
use crate::named::named_enum;
use crate::nft_look::NftLook;
use crate::seeded_random::SeededRandom;
use crate::seeded_random::hash_text;
use crate::vessel::Vessel;

/// How scarce an NFT is inside its collection, and so how hard its husk
/// fights, how hard it is to draw out, and how much it is worth to absorb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum Rarity {
	Common,
	Uncommon,
	Rare,
	Epic,
}

named_enum!(Rarity {
	Common => "common",
	Uncommon => "uncommon",
	Rare => "rare",
	Epic => "epic",
});

impl Rarity {
	/// The ward a husk of this rarity starts a hunt with.
	pub const fn ward(self) -> i64 {
		match self {
			Self::Common => 280,
			Self::Uncommon => 420,
			Self::Rare => 760,
			Self::Epic => 2800,
		}
	}

	/// Experience for absorbing it with a plain throw.
	pub const fn xp(self) -> i64 {
		match self {
			Self::Common => 40,
			Self::Uncommon => 70,
			Self::Rare => 120,
			Self::Epic => 210,
		}
	}

	/// Anima for absorbing it with a plain throw.
	pub const fn anima(self) -> i64 {
		match self {
			Self::Common => 16,
			Self::Uncommon => 28,
			Self::Rare => 48,
			Self::Epic => 85,
		}
	}

	/// The stand-in market price, in lamports (a billionth of one SOL).
	pub const fn lamports(self) -> i64 {
		match self {
			Self::Common => 20_000_000,
			Self::Uncommon => 45_000_000,
			Self::Rare => 110_000_000,
			Self::Epic => 260_000_000,
		}
	}

	/// How hard a husk of this rarity's sigil is to trace.
	pub const fn sigil(self) -> SigilShape {
		match self {
			Self::Common => SigilShape::new(3, 90.0, 8.0, 0.6, 0, None),
			Self::Uncommon => SigilShape::new(4, 110.0, 7.0, 0.7, 1, None),
			Self::Rare => SigilShape::new(5, 130.0, 6.0, 0.8, 2, Some(6.0)),
			Self::Epic => SigilShape::new(6, 160.0, 5.5, 0.9, 3, Some(5.0)),
		}
	}
}

/// A collection whose NFTs can be released into the veil and hunted.
///
/// These are real collections from Solana's first wave, chosen because each
/// has one clear creature and has long since gone quiet. They are
/// simulated: the game owns no NFT of theirs, copies none of their art and
/// has no agreement with their holders. Each is given a creature we
/// modelled ourselves. See docs/nfts.md and
/// docs/research/solana-collections.md.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum NftCollection {
	DegenApes,
	Thugbirdz,
	PeskyPenguins,
	Sollamas,
	Solarians,
}

named_enum!(NftCollection {
	DegenApes => "degenApes",
	Thugbirdz => "thugbirdz",
	PeskyPenguins => "peskyPenguins",
	Sollamas => "sollamas",
	Solarians => "solarians",
});

const STANDARD_RARITIES: [Rarity; 8] = [
	Rarity::Common,
	Rarity::Common,
	Rarity::Common,
	Rarity::Common,
	Rarity::Uncommon,
	Rarity::Uncommon,
	Rarity::Rare,
	Rarity::Epic,
];

const _: () = assert!(NftCollection::ALL.len() * STANDARD_RARITIES.len() <= 64);

impl NftCollection {
	/// How many absorbed items complete the collection's set.
	pub const SET_SIZE: usize = 3;

	/// The collection's name, as its creators would have published it.
	pub const fn title(self) -> &'static str {
		match self {
			Self::DegenApes => "Degenerate Ape Academy",
			Self::Thugbirdz => "Thugbirdz",
			Self::PeskyPenguins => "Pesky Penguins",
			Self::Sollamas => "Sollamas",
			Self::Solarians => "Solarians",
		}
	}

	/// The body every husk from this collection wears.
	pub const fn vessel(self) -> Vessel {
		match self {
			Self::DegenApes => Vessel::Ape,
			Self::Thugbirdz => Vessel::Bird,
			Self::PeskyPenguins => Vessel::Penguin,
			Self::Sollamas => Vessel::Llama,
			Self::Solarians => Vessel::Robot,
		}
	}

	/// The rarity of each numbered item, in serial order.
	pub const fn rarities(self) -> &'static [Rarity] {
		&STANDARD_RARITIES
	}
}

/// One NFT a player can own, release and hunt. On the wire it is its
/// [`id`](Self::id), such as `thugbirdz:3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Nft {
	pub collection: NftCollection,

	/// The item's number inside its collection, starting at 1.
	pub serial: usize,
}

impl Nft {
	pub const fn new(collection: NftCollection, serial: usize) -> Self {
		Self { collection, serial }
	}

	/// Reads an NFT back from its `id`, such as `thugbirdz:3`.
	pub fn parse(id: &str) -> Result<Self, FormatError> {
		let Some((col, serial_str)) = id.split_once(':') else {
			return Err(FormatError::with_input("Not an NFT id", id));
		};
		if serial_str.contains(':') {
			return Err(FormatError::with_input("Not an NFT id", id));
		}
		let Some(serial) = crate::parse::parse_int(serial_str) else {
			return Err(FormatError::with_input("Not an NFT id", id));
		};

		let collection = NftCollection::from_name(col)
			.ok_or_else(|| FormatError::with_input("No such collection", id))?;

		if serial < 1 || serial > collection.rarities().len() as i64 {
			return Err(FormatError::with_input(
				format!("No such item in {}", collection.title()),
				id,
			));
		}

		Ok(Self::new(collection, serial as usize))
	}

	/// Its bit in a `u64` mask over the 40-item catalogue, or `None` when
	/// `serial` lies outside the collection's published range (`1..=8`).
	pub(crate) const fn catalogue_bit(self) -> Option<u64> {
		if self.serial >= 1 && self.serial <= STANDARD_RARITIES.len() {
			Some(1_u64 << (self.collection.index() * STANDARD_RARITIES.len() + (self.serial - 1)))
		} else {
			None
		}
	}

	/// Writes `{collection}:{serial}` into `buf` without `core::fmt`.
	fn format_id<'a>(&self, buf: &'a mut [u8; 40]) -> &'a str {
		let name = self.collection.name().as_bytes();
		let mut len = name.len();
		buf[..len].copy_from_slice(name);
		buf[len] = b':';
		len += 1;

		let mut serial = self.serial;
		if serial < 10 {
			buf[len] = b'0' + serial as u8;
			len += 1;
		} else {
			let mut digits = [0_u8; 20];
			let mut count = 0;
			while serial > 0 {
				digits[count] = b'0' + (serial % 10) as u8;
				serial /= 10;
				count += 1;
			}
			for &digit in digits[..count].iter().rev() {
				buf[len] = digit;
				len += 1;
			}
		}

		core::str::from_utf8(&buf[..len]).unwrap_or("")
	}

	pub fn id(&self) -> String {
		let mut buf = [0_u8; 40];
		self.format_id(&mut buf).to_owned()
	}

	pub fn rarity(&self) -> Rarity {
		let rarities = self.collection.rarities();
		let index = self
			.serial
			.saturating_sub(1)
			.min(rarities.len().saturating_sub(1));
		rarities[index]
	}

	/// The name shown on a market listing, such as "Thugbirdz #3".
	pub fn title(&self) -> String {
		format!("{} #{}", self.collection.title(), self.serial)
	}

	/// The file stem of the item's portrait.
	pub fn image_key(&self) -> String {
		format!("{}_{}", self.collection.name(), self.serial)
	}

	/// How this NFT dresses its collection's creature.
	pub fn look(&self) -> NftLook {
		NftLook::of(self)
	}

	/// A stand-in for the item's on-chain mint address.
	///
	/// It has the shape of a Solana address so the interface can be laid out
	/// honestly, and it belongs to no real account.
	pub fn mock_mint(&self) -> String {
		const ALPHABET: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
		let mut id_buf = [0_u8; 40];
		let id = self.format_id(&mut id_buf).as_bytes();
		let mut key_buf = [0_u8; 48];
		key_buf[..5].copy_from_slice(b"mint:");
		key_buf[5..5 + id.len()].copy_from_slice(id);
		let key = core::str::from_utf8(&key_buf[..5 + id.len()]).unwrap_or("");
		let mut random = SeededRandom::new(hash_text(key));

		(0..44)
			.map(|_| char::from(ALPHABET[random.next_index(ALPHABET.len())]))
			.collect()
	}
}

impl fmt::Display for Nft {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		let mut buf = [0_u8; 40];
		formatter.write_str("Nft(")?;
		formatter.write_str(self.format_id(&mut buf))?;
		formatter.write_str(")")
	}
}

impl Serialize for Nft {
	fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
		let mut buf = [0_u8; 40];
		serializer.serialize_str(self.format_id(&mut buf))
	}
}

impl<'de> Deserialize<'de> for Nft {
	fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
		struct Visitor;

		impl serde::de::Visitor<'_> for Visitor {
			type Value = Nft;

			fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
				formatter.write_str("an NFT id")
			}

			fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
				Nft::parse(value).map_err(E::custom)
			}
		}

		deserializer.deserialize_str(Visitor)
	}
}

/// The serials a guest practice skin may wear: the common and uncommon
/// items of its host collection, and nothing rarer.
const PRACTICE_SERIALS: [usize; 6] = [1, 2, 3, 4, 5, 6];

/// A project from another chain that can be practised against, and never
/// owned.
///
/// A guest project is an off-market label, not a collection: it has no
/// wallet entry, listing, price, metadata or reward, and its name is never
/// an [`Nft`] id. [`skin`](Self::skin) dresses a practice hunt in an existing
/// Reapers creature instead, so the guest's identity stays separate from the
/// item that fights. See docs/nfts.md and
/// docs/research/cross-chain-collections.md.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum GuestProject {
	MekaVerse,
	Chikn,
}

named_enum!(GuestProject {
	MekaVerse => "mekaVerse",
	Chikn => "chikn",
});

impl GuestProject {
	/// The project's name as its makers write it.
	pub const fn title(self) -> &'static str {
		match self {
			Self::MekaVerse => "MekaVerse",
			Self::Chikn => "Chikn",
		}
	}

	/// The chain the real project lives on.
	///
	/// Practice itself touches no chain.
	pub const fn chain(self) -> &'static str {
		match self {
			Self::MekaVerse => "Ethereum",
			Self::Chikn => "Avalanche",
		}
	}

	/// A deterministic practice skin: a common or uncommon item of the
	/// existing Reapers collection whose creature stands in for the guest.
	///
	/// `MekaVerse` borrows the Solarians robot and `Chikn` the Thugbirdz
	/// bird.
	/// The same seed always chooses the same item, and the result is an
	/// ordinary market item of its host collection, not a guest token.
	pub fn skin(self, seed: i64) -> Nft {
		let collection = match self {
			Self::MekaVerse => NftCollection::Solarians,
			Self::Chikn => NftCollection::Thugbirdz,
		};
		let mut random = SeededRandom::new(seed);

		Nft::new(collection, random.pick(&PRACTICE_SERIALS))
	}
}

/// Every NFT the stand-in market lists.
pub fn market_listings() -> Vec<Nft> {
	NftCollection::ALL
		.into_iter()
		.flat_map(|collection| {
			(1..=collection.rarities().len()).map(move |serial| Nft::new(collection, serial))
		})
		.collect()
}

/// Lamports in one SOL.
pub const LAMPORTS_PER_SOL: i64 = 1_000_000_000;
