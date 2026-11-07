//! Math expressions for Ω: a lossless LaTeX syntax tree, the expression tree
//! it means, and a canonical encoder, as the README's "Math expressions"
//! section proposes.
//!
//! Three layers, as in the other front ends:
//!
//! - [`parse`] reads any string into a [`Cst`] whose printing gives the input
//!   back byte for byte (L1, L2), whatever it holds.
//! - [`decode`] reads what the syntax tree means: an [`Expr`], with a [`Diag`]
//!   for anything it left as an opaque leaf.
//! - [`encode`] writes an [`Expr`] in the canonical LaTeX style, and refuses
//!   with [`Unexpressible`] a tree this notation cannot write so that it
//!   reads back the same (L11 covers the trees it can).
//!
//! [`unicode`] is the second notation: the same [`Expr`] written with the
//! characters themselves, with its own `read` and `encode`.
//!
//! The symbol tables are generated from docutils (`tools/gen_math_tables.py`).

pub mod cst;
mod decode;
mod encode;
mod expr;
mod symbols;
pub mod tables;
pub mod unicode;

pub use cst::{Cst, parse};
pub use decode::{Decoded, decode, read};
pub use encode::{Unexpressible, encode};
pub use expr::{Class, Diag, Expr};
