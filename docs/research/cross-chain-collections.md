# Cross-chain guest collections in practice

Researched 2026-12-12 from public web pages. No images, metadata or files were downloaded, and no artwork was viewed.

Two projects from other chains sit in a typed, off-market practice catalogue in `reapers_rules`, MekaVerse on Ethereum and Chikn on Avalanche. The catalogue holds a name and a chain for each. The game calls no guest contract, reads no guest wallet and carries no guest price or metadata. A guest skin is an existing Reapers creature, a Solarians robot or a Thugbirdz bird, chosen from a seed. The practice catalogue holds no real guest asset.

## The two guests

| Project | Chain | Items | Owners | Floor (USD) | Recorded high (USD) | 24h volume |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [MekaVerse](https://www.coingecko.com/en/nft/mekaverse) | Ethereum | 8,888 | 4,145 | $18.10 | $8,627.49 | 0 |
| [Chikn](https://www.coingecko.com/en/nft/chikn) | Avalanche | 10,000 | 1,910 | $14.29 | $6,138.77 | 0 |

Both snapshots are floor-only, with zero 24-hour volume, and each floor is about 99.8% below its recorded high. A floor with no trades is a quote and shows no demand.

A quiet market says little about abandonment. [Eggnite](https://eggnite.chikn.farm/) self-reports about 500,000 AVAX of ecosystem volume across Chikn and its related collections. That is the project's own figure. It does not verify this collection's trading. MekaVerse launched with heavy demand. [Decrypt reported](https://decrypt.co/82957/mekaverse-60m-ethereum-sales-nfts) over $53.7 million of secondary sales in under 24 hours. Past demand grants no licence and present silence abandons no mark. We assume the marks remain in force and unlicensed.

## Why these two

MekaVerse's mecha portraits fit the Solarians robot, and Chikn's chicken avatars fit the Thugbirdz bird. In the rules, `GuestProject::skin` returns an ordinary common or uncommon item of the host collection, so the guest identity stays separate from the Reapers skin and no guest id or guest art enters the catalogue. Both gaits and difficulty come from the existing host. The robot walks, the bird flies, and practice never reaches rare or epic tiers.

## Considered and deferred

- **0N1 Force** (Ethereum) has a $46.89 floor against a $15,502.67 recorded high on [CoinGecko](https://www.coingecko.com/en/nft/0n1force). The spectral human form has no fitting original Reapers body, so it stays deferred until a new creature is modelled.
- **Kaiju Kingz** (Ethereum) has a $10.82 floor on [CoinGecko](https://www.coingecko.com/en/nft/kaiju-kingz). No original Reapers body fits it without modelling a new creature, so it stays deferred.
- **Smol Brain** (Arbitrum) has 10,645 assets, 2,905 owners, a $15.06 floor against a $2,314.79 recorded high and 13 sales on [CoinGecko](https://www.coingecko.com/en/nft/smol-brains). The page was cached about three months before this research, so the figures are stale and the project stays deferred until fresh data is read.
- **onchain gaias** (Base) has 5,556 assets, 2,262 owners, a $23.94 floor against a $5,289.61 recorded high and 1 sale on [CoinGecko](https://www.coingecko.com/en/nft/onchain-gaias). The page was cached about three months before this research, so the figures are stale and the project stays deferred until fresh data is read.

Adding a body is a deliberate act under [nfts.md](../nfts.md), so none of these is in the practice catalogue.

## Before any real integration

Practice runs inside Reapers. Any right to use a guest name or its art remains hypothetical until the holder agrees to it. A real guest collection would need four things at minimum.

- the rights holder's agreement to use the name and any on-chain data.
- verified ownership read from that project's own chain, with the wallet, contract and asset-standard checks that implies.
- an explicit opt-in per chain, because chains do not share a wallet, RPC or asset standard.
- a licence and provenance review for anything displayed.

Nothing in the game carries a guest project's price, metadata or token id. The catalogue holds a label, a chain and a deterministic skin.
