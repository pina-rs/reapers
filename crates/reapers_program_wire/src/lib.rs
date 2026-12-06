//! The Pod wire layer of `pina`, under the name the generated client uses.
//!
//! The generated sources in `reapers_program_client` name their wire types as
//! `pina::PinaPod` and hand the derive `pina::pinapod` as its crate path. They
//! need nothing else from the framework, and the client must build for
//! `wasm32-unknown-unknown`: `pina` 0.26's entrypoint module asserts an 8-byte
//! account-pointer alignment that no 32-bit target's `AccountView` has, so it
//! does not compile there. This crate re-exports the Pod layer under `pina`,
//! which keeps `pina generate`'s output compiling without pulling the on-chain
//! framework into the app's Wasm guest.

#![no_std]

pub use pinapod;
pub use pinapod::PinaPod;
pub use pinapod::PinaPodCompact;
pub use pinapod::PinaPodError;
pub use pinapod::PinaPodFixed;
pub use pinapod::PinaPodPatch;
pub use pinapod::String;
pub use pinapod::Vec;
pub use pinapod::ZcElem;
pub use pinapod::ZcField;
pub use pinapod::ZcValidate;
