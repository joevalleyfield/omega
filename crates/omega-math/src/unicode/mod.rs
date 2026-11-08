//! The Unicode notation: math written with the characters themselves
//! (`∑ᵢ₌₀ⁿ aᵢ ≤ √(x+1)`), read and written by rule so that it decodes as well
//! as it encodes (README, Math expressions, M6).
//!
//! The grammar, which the encoder keeps to and the decoder reads:
//!
//! - A symbol is its own character, classed by the tables behind the LaTeX
//!   notation (`≤` is a relation, `∑` a big operator). ASCII `-`, `*` and `:`
//!   are read as `−`, `∗` and `∶`.
//! - Letters are identifiers; a run of ASCII letters that is exactly a function
//!   name (`sin`) is that function. Spaces and line breaks only separate.
//! - Digits make a number, with a decimal part after a point.
//! - A script follows its base: a run of superscript characters (`x²`), of
//!   subscript characters (`aᵢ`), or `^` / `_` with an operand. At most one of
//!   each. A gap may come before `^` or `_`, and before a script character
//!   that finishes a pair (`∑ᵢ₌₁ ⁿ⁺¹`), where it is layout.
//! - An *operand* is one primary with its scripts, or a parenthesized group
//!   whose parentheses are consumed (`x^(n+1)`, `√(x+1)`, `a⁄(b+c)`).
//!   Elsewhere parentheses are ordinary symbols. A `⁄` takes the primary
//!   before it (or the group before it when that ends in `)`) and the operand
//!   after it; `√`, `∛` and `∜` take an operand.
//! - `"…"` is text, a combining mark makes an accent, a styled letter (`ℝ`)
//!   is an alphabet, and the Unicode space characters are spacing.
//! - Whatever no rule reads is kept as an opaque leaf, with a diagnostic.
//!
//! Constructs this notation has no spelling for (growing delimiters,
//! environments, style switches, most accents and alphabets) are refused by
//! the encoder, and the projection falls back to a notation that has one.

mod decode;
mod encode;
mod kinds;
mod tables;

pub use decode::read;
pub use encode::encode;
