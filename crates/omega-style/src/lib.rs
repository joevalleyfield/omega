//! Style configs (README, "Config schema and community drafts"): reading one,
//! its content hash, and finding one by selector.
//!
//! Nothing applies a style yet, and resolving a selector doesn't say that the
//! style is proven (L5). No write, projection or command reads this crate.

mod config;
mod store;

pub use config::{Config, ConfigError, Format, Formatter, Hash, Value, known_choices};
pub use store::{Layer, ResolveError, Resolved, Store};
