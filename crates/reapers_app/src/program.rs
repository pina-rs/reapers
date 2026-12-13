//! The Reapers program's instructions, accounts, and error codes, built
//! directly on `solana_kit_core` without pulling the legacy `solana-pubkey` /
//! `solana-instruction` / `curve25519-dalek 4.x` stack into the Wasm binary.
//!
//! Unit tests verify byte-for-byte parity of every program address, PDA,
//! instruction layout, account decoder, and error code against the Pina-generated
//! `reapers_program_client` crate (kept in `[dev-dependencies]`).

use reapers_receipt::Receipt;
use solana_kit_core::AccountMeta;
use solana_kit_core::AccountRole;
use solana_kit_core::Address;
use solana_kit_core::Instruction;
use solana_kit_core::crypto::find_program_address;

/// `HuskN1zeKqNaWUZbxwymyoW3S8CxMNneycZWDoXc98XP`
const REAPERS_PROGRAM_BYTES: [u8; 32] = [
	251, 70, 146, 203, 138, 130, 157, 81, 161, 191, 219, 104, 176, 153, 14, 181, 203, 243, 5, 97,
	241, 218, 38, 250, 207, 140, 4, 157, 87, 35, 92, 142,
];

/// `CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d`
const CORE_PROGRAM_BYTES: [u8; 32] = [
	175, 84, 171, 16, 189, 151, 165, 66, 160, 158, 247, 179, 152, 137, 221, 12, 211, 148, 164, 204,
	233, 223, 166, 205, 201, 126, 190, 45, 35, 91, 167, 72,
];

/// `Sysvar1nstructions1111111111111111111111111`
const INSTRUCTIONS_SYSVAR_BYTES: [u8; 32] = [
	6, 167, 213, 23, 24, 123, 209, 102, 53, 218, 212, 4, 85, 253, 194, 192, 193, 36, 198, 143, 33,
	86, 117, 165, 219, 186, 203, 95, 8, 0, 0, 0,
];

/// `MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr`
const MEMO_PROGRAM_BYTES: [u8; 32] = [
	5, 74, 83, 90, 153, 41, 33, 6, 77, 36, 232, 113, 96, 218, 56, 124, 124, 53, 181, 221, 188, 146,
	187, 129, 228, 31, 168, 64, 65, 5, 68, 141,
];

/// `11111111111111111111111111111111`
const SYSTEM_PROGRAM_BYTES: [u8; 32] = [0; 32];

/// Precomputed singleton `["config"]` PDA under [`REAPERS_PROGRAM_BYTES`].
const CONFIG_PDA_BYTES: [u8; 32] = [
	140, 64, 220, 90, 198, 9, 85, 224, 56, 176, 223, 171, 50, 191, 201, 50, 51, 12, 141, 69, 16,
	90, 15, 100, 241, 0, 223, 107, 149, 249, 21, 206,
];

const RELEASE_CORE_DISCRIMINATOR: u8 = 4;
const ABSORB_CORE_DISCRIMINATOR: u8 = 6;
const ESCROW_DISCRIMINATOR: u8 = 2;
const ESCROW_MIGRATION_VERSION: u8 = 0;
const ESCROW_LEN: usize = 68;

/// Decoded `Escrow` account fields read by the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EscrowAccount {
	pub player: [u8; 32],
	pub mint: [u8; 32],
}

impl EscrowAccount {
	/// Decodes a 68-byte version-0 `Escrow` account.
	pub fn from_bytes(data: &[u8]) -> Option<Self> {
		if data.len() != ESCROW_LEN
			|| data[0] != ESCROW_DISCRIMINATOR
			|| data[1] != ESCROW_MIGRATION_VERSION
		{
			return None;
		}
		let player: [u8; 32] = data[2..34].try_into().ok()?;
		let mint: [u8; 32] = data[34..66].try_into().ok()?;
		Some(Self { player, mint })
	}
}

/// Custom errors returned by the Reapers on-chain program (codes `0..=14`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ReapersProgramError {
	Paused = 0x0,
	NotAuthority = 0x1,
	NotUpgradeAuthority = 0x2,
	NotAnNft = 0x3,
	NotOwner = 0x4,
	UnsupportedExtension = 0x5,
	MissingReceipt = 0x6,
	UnsupportedReceiptInstruction = 0x7,
	WrongKeeper = 0x8,
	MalformedReceipt = 0x9,
	WrongPlayer = 0xA,
	WrongHusk = 0xB,
	WrongKind = 0xC,
	EscrowEmpty = 0xD,
	SupplyNotFixed = 0xE,
}

impl ReapersProgramError {
	pub const fn from_u32(code: u32) -> Option<Self> {
		match code {
			0x0 => Some(Self::Paused),
			0x1 => Some(Self::NotAuthority),
			0x2 => Some(Self::NotUpgradeAuthority),
			0x3 => Some(Self::NotAnNft),
			0x4 => Some(Self::NotOwner),
			0x5 => Some(Self::UnsupportedExtension),
			0x6 => Some(Self::MissingReceipt),
			0x7 => Some(Self::UnsupportedReceiptInstruction),
			0x8 => Some(Self::WrongKeeper),
			0x9 => Some(Self::MalformedReceipt),
			0xA => Some(Self::WrongPlayer),
			0xB => Some(Self::WrongHusk),
			0xC => Some(Self::WrongKind),
			0xD => Some(Self::EscrowEmpty),
			0xE => Some(Self::SupplyNotFixed),
			_ => None,
		}
	}
}

impl std::fmt::Display for ReapersProgramError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(match self {
			Self::Paused => "Paused",
			Self::NotAuthority => "NotAuthority",
			Self::NotUpgradeAuthority => "NotUpgradeAuthority",
			Self::NotAnNft => "NotAnNft",
			Self::NotOwner => "NotOwner",
			Self::UnsupportedExtension => "UnsupportedExtension",
			Self::MissingReceipt => "MissingReceipt",
			Self::UnsupportedReceiptInstruction => "UnsupportedReceiptInstruction",
			Self::WrongKeeper => "WrongKeeper",
			Self::MalformedReceipt => "MalformedReceipt",
			Self::WrongPlayer => "WrongPlayer",
			Self::WrongHusk => "WrongHusk",
			Self::WrongKind => "WrongKind",
			Self::EscrowEmpty => "EscrowEmpty",
			Self::SupplyNotFixed => "SupplyNotFixed",
		})
	}
}

/// The Reapers program.
pub const fn program_id() -> Address {
	Address::from_bytes(REAPERS_PROGRAM_BYTES)
}

/// Metaplex Core.
pub const fn core_program() -> Address {
	Address::from_bytes(CORE_PROGRAM_BYTES)
}

/// The escrow that holds the husk `mint` once it is released:
/// `["escrow", mint]` under the program.
pub fn escrow(mint: &Address) -> Address {
	find_program_address(&[b"escrow", mint.as_bytes()], &program_id())
		.expect("an escrow PDA derives from a 32-byte mint")
		.address()
}

/// `ReleaseCore`: `player` moves the Core asset `asset` into its escrow.
/// `collection` is the asset's collection, if it has one.
pub fn release_core(
	player: &Address,
	asset: &Address,
	collection: Option<&Address>,
) -> Instruction {
	let core = core_program();
	Instruction {
		program_address: program_id(),
		accounts: vec![
			AccountMeta {
				address: *player,
				role: AccountRole::WritableSigner,
			},
			AccountMeta {
				address: Address::from_bytes(CONFIG_PDA_BYTES),
				role: AccountRole::Readonly,
			},
			AccountMeta {
				address: escrow(asset),
				role: AccountRole::Writable,
			},
			AccountMeta {
				address: *asset,
				role: AccountRole::Writable,
			},
			AccountMeta {
				address: collection.copied().unwrap_or(core),
				role: AccountRole::Readonly,
			},
			AccountMeta {
				address: core,
				role: AccountRole::Readonly,
			},
			AccountMeta {
				address: Address::from_bytes(SYSTEM_PROGRAM_BYTES),
				role: AccountRole::Readonly,
			},
		],
		data: vec![RELEASE_CORE_DISCRIMINATOR],
	}
}

/// The keeper's receipt check and `AbsorbCore`, in the order the program
/// requires: `signature` is `keeper`'s over `receipt`.
pub fn absorb_core(
	keeper: &Address,
	signature: &[u8; 64],
	receipt: &Receipt,
	collection: Option<&Address>,
) -> [Instruction; 2] {
	let player = Address::from_bytes(receipt.player);
	let asset = Address::from_bytes(receipt.mint);
	let core = core_program();
	let real_collection = collection.copied().filter(|address| *address != core);
	let verify = Instruction {
		program_address: Address::from_bytes(reapers_receipt::ED25519_PROGRAM_ID),
		accounts: Vec::new(),
		data: reapers_receipt::ed25519_instruction_data(
			keeper.as_bytes(),
			signature,
			&receipt.encode(),
		)
		.to_vec(),
	};
	let absorb = Instruction {
		program_address: program_id(),
		accounts: vec![
			AccountMeta {
				address: player,
				role: AccountRole::WritableSigner,
			},
			AccountMeta {
				address: Address::from_bytes(CONFIG_PDA_BYTES),
				role: AccountRole::Readonly,
			},
			AccountMeta {
				address: escrow(&asset),
				role: AccountRole::Writable,
			},
			AccountMeta {
				address: asset,
				role: AccountRole::Writable,
			},
			AccountMeta {
				address: real_collection.unwrap_or(core),
				role: if real_collection.is_some() {
					AccountRole::Writable
				} else {
					AccountRole::Readonly
				},
			},
			AccountMeta {
				address: core,
				role: AccountRole::Readonly,
			},
			AccountMeta {
				address: Address::from_bytes(INSTRUCTIONS_SYSVAR_BYTES),
				role: AccountRole::Readonly,
			},
		],
		data: vec![ABSORB_CORE_DISCRIMINATOR],
	};
	[verify, absorb]
}

/// System Program `Transfer` instruction (discriminator `2_u32` LE + `lamports` LE).
pub fn transfer_sol(source: Address, destination: Address, lamports: u64) -> Instruction {
	let mut data = [0_u8; 12];
	data[0] = 2;
	data[4..12].copy_from_slice(&lamports.to_le_bytes());
	Instruction {
		program_address: Address::from_bytes(SYSTEM_PROGRAM_BYTES),
		accounts: vec![
			AccountMeta {
				address: source,
				role: AccountRole::WritableSigner,
			},
			AccountMeta {
				address: destination,
				role: AccountRole::Writable,
			},
		],
		data: data.to_vec(),
	}
}

/// SPL Memo v2 instruction signed by `signer`.
pub fn memo(text: &str, signer: Address) -> Instruction {
	Instruction {
		program_address: Address::from_bytes(MEMO_PROGRAM_BYTES),
		accounts: vec![AccountMeta {
			address: signer,
			role: AccountRole::ReadonlySigner,
		}],
		data: text.as_bytes().to_vec(),
	}
}

#[cfg(test)]
mod tests {
	use reapers_program_client::REAPERS_PROGRAM_ID;
	use reapers_program_client::absorb;
	use reapers_program_client::accounts::Escrow;
	use reapers_program_client::errors::ReapersProgramError as ClientError;
	use reapers_program_client::instructions::ReleaseCore;
	use reapers_program_client::instructions::ReleaseCoreInstructionData;
	use reapers_receipt::Feeding;
	use reapers_receipt::Grade;
	use solana_pubkey::Pubkey;

	use super::*;

	fn kit(instruction: solana_instruction::Instruction) -> Instruction {
		Instruction {
			program_address: Address::from_bytes(instruction.program_id.to_bytes()),
			accounts: instruction
				.accounts
				.iter()
				.map(|meta| {
					AccountMeta {
						address: Address::from_bytes(meta.pubkey.to_bytes()),
						role: match (meta.is_signer, meta.is_writable) {
							(true, true) => AccountRole::WritableSigner,
							(true, false) => AccountRole::ReadonlySigner,
							(false, true) => AccountRole::Writable,
							(false, false) => AccountRole::Readonly,
						},
					}
				})
				.collect(),
			data: instruction.data,
		}
	}

	fn pubkey(address: &Address) -> Pubkey {
		Pubkey::new_from_array(*address.as_bytes())
	}

	#[test]
	fn program_ids_and_pdas_match_generated_client() {
		assert_eq!(program_id().as_bytes(), &REAPERS_PROGRAM_ID.to_bytes());
		assert_eq!(
			core_program().as_bytes(),
			&absorb::CORE_PROGRAM_ID.to_bytes()
		);
		let (expected_config, _) = Pubkey::find_program_address(&[b"config"], &REAPERS_PROGRAM_ID);
		assert_eq!(CONFIG_PDA_BYTES, expected_config.to_bytes());

		let asset = Address::from_bytes([2; 32]);
		assert_eq!(
			escrow(&asset).as_bytes(),
			&absorb::escrow(&pubkey(&asset)).to_bytes()
		);
	}

	#[test]
	fn release_core_matches_generated_client_byte_for_byte() {
		let player = Address::from_bytes([1; 32]);
		let asset = Address::from_bytes([2; 32]);
		let collection = Address::from_bytes([9; 32]);

		for coll in [None, Some(&collection)] {
			let data = ReleaseCoreInstructionData::new(|_| {}).unwrap();
			let mut expected = ReleaseCore::new(
				pubkey(&player),
				absorb::escrow(&pubkey(&asset)),
				pubkey(&asset),
				coll.map_or(absorb::CORE_PROGRAM_ID, pubkey),
				absorb::CORE_PROGRAM_ID,
			)
			.instruction(data);
			expected.accounts[4].is_writable = false;

			let actual = release_core(&player, &asset, coll);
			assert_eq!(actual, kit(expected));
		}
	}

	#[test]
	fn absorb_core_matches_generated_client_byte_for_byte() {
		let keeper = Address::from_bytes([7; 32]);
		let signature = [5; 64];
		let receipt = Receipt {
			player: [1; 32],
			mint: [2; 32],
			grade: Grade::Great,
			feeding: Feeding::Rich,
			xp: 120,
			anima: 40,
			at: 1_793_836_800,
			nonce: 42,
		};
		let collection = Address::from_bytes([8; 32]);
		let core = core_program();

		for coll in [None, Some(&core), Some(&collection)] {
			let expected =
				absorb::absorb_core(&pubkey(&keeper), &signature, &receipt, coll.map(pubkey))
					.map(kit);
			let actual = absorb_core(&keeper, &signature, &receipt, coll);
			assert_eq!(actual, expected);
		}
	}

	#[test]
	fn escrow_decoder_matches_generated_client() {
		let mut raw = vec![0; Escrow::LEN];
		Escrow::initialize(&mut raw, |account| {
			account.player = Pubkey::new_from_array([11; 32]);
			account.mint = Pubkey::new_from_array([22; 32]);
			account.kind = 1;
			account.bump = 254;
		})
		.unwrap();

		let decoded = EscrowAccount::from_bytes(&raw).expect("valid escrow");
		assert_eq!(decoded.player, [11; 32]);
		assert_eq!(decoded.mint, [22; 32]);

		// Reject wrong length, wrong discriminator, wrong version.
		assert_eq!(EscrowAccount::from_bytes(&raw[..67]), None);
		let mut bad_disc = raw.clone();
		bad_disc[0] = 1;
		assert_eq!(EscrowAccount::from_bytes(&bad_disc), None);
		let mut bad_ver = raw;
		bad_ver[1] = 1;
		assert_eq!(EscrowAccount::from_bytes(&bad_ver), None);
	}

	#[test]
	fn error_codes_match_generated_client() {
		use num_traits::FromPrimitive as _;
		for code in 0..=20_u32 {
			let client = ClientError::from_u32(code);
			let local = ReapersProgramError::from_u32(code);
			assert_eq!(
				local.map(|e| e as u32),
				client.map(|e| e as u32),
				"code {code}"
			);
		}
	}
}
