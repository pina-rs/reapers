---
reapers_program: major
reapers_program_client: major
reapers_program_wire: patch
---

# Move to Pina 0.27.0 and ABI 0.22

The migration history is a fresh ABI 0.22 baseline: a program built from it is not an upgrade of one built with Pina 0.26, which was never published. The ABI 0.21 records are kept unchanged in `crates/reapers_program/migrations-abi-0.21/`.

The generated client's `Migrate` instruction now takes a list of stale accounts and an optional step cap, in place of the `config` and `escrow` slots.
