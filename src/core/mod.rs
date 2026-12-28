//! RuEssentials-style pure core: the claim engine and everything testable
//! without the game. The Horizon glue lives in [`crate::horizon`].

pub mod commands;
pub mod defaults;
pub mod json;
pub mod model;
pub mod store;
pub mod toml_lite;

pub use commands::{Args, Outcome, Sender};
pub use defaults::DEFAULT_CONFIG_TOML;
pub use model::{claim_id, Claim, Database, Region};
