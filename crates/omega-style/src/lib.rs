//! Style configs (README, "Config schema and community drafts"): reading one,
//! its content hash, and finding one by selector.
//!
//! Resolving a selector doesn't say that the style can be named; [`unnameable`]
//! does. [`project`] reads which style a project chose for a file and gives
//! writes what it fixes. The residual walks read a config, and nothing stores
//! what they find.

mod config;
mod nameable;
pub mod print;
pub mod project;
pub mod residual;
mod store;

pub use config::{Config, ConfigError, Format, Formatter, Hash, Value, known_choices};
pub use nameable::{Proven, proven, unnameable};
pub use store::{Candidate, Layer, ResolveError, Resolved, Store};
