//! Style configs (README, "Config schema and community drafts"): reading one,
//! its content hash, and finding one by selector.
//!
//! Resolving a selector doesn't say that the style is proven (L5). No write or
//! projection reads this crate; `omega-md`'s residual reads a config, and
//! nothing stores what it finds.

mod config;
pub mod residual;
mod store;

pub use config::{Config, ConfigError, Format, Formatter, Hash, Value, known_choices};
pub use store::{Layer, ResolveError, Resolved, Store};
