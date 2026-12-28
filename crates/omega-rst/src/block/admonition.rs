//! What an admonition directive holds: docutils' `parse_directive_block` for
//! the ten directives of `directives/admonitions.py`, which are the directives
//! whose content is read (README, "Admonitions").

use std::ops::Range;

use super::list::field_marker;
use super::{Row, trim_blank_end};
use crate::text::{is_blank_char, unescape};

/// The directive with a title and no kind.
pub(crate) const GENERAL: &str = "admonition";

/// The kind a directive's or a class's name gives, whatever its letter case.
pub(crate) fn kind(name: &str) -> Option<&'static str> {
    omega_core::ADMONITIONS
        .iter()
        .find(|kind| kind.eq_ignore_ascii_case(name))
        .copied()
}

/// The parts of an admonition, as ranges of the rows given.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Parts {
    /// The rows of the title.
    pub(super) title: Option<Range<usize>>,
    /// The row of the `:class:` option that gives a titled one its kind.
    pub(super) class: Option<usize>,
    /// The rows of the content.
    pub(super) content: Range<usize>,
}

/// The parts of the directive `name` whose text, from after its `::`, is
/// `rows`. `None` for another directive, one that docutils reports an error
/// for, and one with more options than Ω reads.
pub(super) fn parts(name: &str, rows: &[Row<'_>]) -> Option<Parts> {
    let titled = name.eq_ignore_ascii_case(GENERAL);
    if !titled && kind(name).is_none() {
        return None;
    }
    let from = usize::from(rows.first().is_some_and(Row::is_blank));
    let end = trim_blank_end(rows, 0..rows.len());
    if from >= end {
        return None;
    }
    // The lines up to the first blank one hold the arguments and options.
    let blank = (from..end).find(|&i| rows[i].is_blank()).unwrap_or(end);
    let options = (from..blank)
        .find(|&i| rows[i].indent == 0 && field_marker(rows[i].body).is_some())
        .unwrap_or(blank);
    let class = match options..blank {
        none if none.is_empty() => None,
        one if titled && one.len() == 1 => {
            class(rows[one.start].body)?;
            Some(one.start)
        }
        _ => return None,
    };
    let (title, content) = if titled {
        let text: String = rows[from..options].iter().map(|r| r.body).collect();
        if unescape(&text).trim_matches(is_blank_char).is_empty() {
            return None;
        }
        (Some(from..options), blank..end)
    } else {
        (None, from..end)
    };
    content
        .clone()
        .any(|i| !rows[i].is_blank())
        .then_some(Parts {
            title,
            class,
            content,
        })
}

/// The kind that the option line `text` gives, if it is a `:class:` with one
/// kind's name and nothing more.
pub(crate) fn class(text: &str) -> Option<&'static str> {
    let (name, value) = text.trim().strip_prefix(':')?.split_once(':')?;
    let value = value.strip_prefix([' ', '\t'])?.trim();
    name.eq_ignore_ascii_case("class")
        .then(|| omega_core::ADMONITIONS.into_iter().find(|&k| k == value))?
}
