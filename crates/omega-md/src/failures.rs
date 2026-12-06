//! Failing on request (`test-failures` feature; tests only).
//!
//! A *mark* is a piece of real Markdown. Any top-level block whose text holds
//! one is read badly: either its printed text changes (the first two adjacent
//! characters that differ, from the mark on, swap, so the lengths agree, the
//! tree stays consistent and the first mismatch is at the mark), or reading
//! panics. The semantic tree is the parser's own, so a marked input
//! keeps the shape it really has, and the failure is the only thing wrong with
//! it. Nothing here depends on a parser bug, so a parser fix can't change what
//! a test built on it means.
//!
//! In process, [`Panache::failing_on`] and [`Panache::panicking_on`] set the
//! marks. A test that runs the binary sets `OMEGA_TEST_FAILURES` instead,
//! which every [`Panache::new`] reads: entries `swap:MARK` or `panic:MARK`
//! joined by the character U+001F.

use omega_core::Block;

use crate::Panache;

/// What reading a marked block does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Swap,
    Panic,
}

#[derive(Debug, Clone)]
pub(crate) struct Failure {
    mark: String,
    how: How,
}

/// The environment variable the binaries read.
pub const ENVIRONMENT: &str = "OMEGA_TEST_FAILURES";

/// What [`ENVIRONMENT`] says, as the value to give it for these marks.
pub fn encode(swap: &[&str], panic: &[&str]) -> String {
    let swaps = swap.iter().map(|m| format!("swap:{m}"));
    let panics = panic.iter().map(|m| format!("panic:{m}"));
    swaps.chain(panics).collect::<Vec<_>>().join("\u{1f}")
}

pub(crate) fn from_environment() -> Vec<Failure> {
    let Ok(value) = std::env::var(ENVIRONMENT) else {
        return Vec::new();
    };
    value
        .split('\u{1f}')
        .filter_map(|entry| {
            let (how, mark) = entry.split_once(':')?;
            let how = match how {
                "swap" => How::Swap,
                "panic" => How::Panic,
                _ => return None,
            };
            Some(Failure {
                mark: mark.to_owned(),
                how,
            })
        })
        .collect()
}

impl Panache {
    /// Also fail on any top-level block whose text holds `mark`: its printed
    /// text has two characters at the mark swapped.
    #[must_use]
    pub fn failing_on(mut self, mark: &str) -> Self {
        self.failures.push(Failure {
            mark: mark.to_owned(),
            how: How::Swap,
        });
        self
    }

    /// Also make reading panic on any top-level block whose text holds `mark`.
    #[must_use]
    pub fn panicking_on(mut self, mark: &str) -> Self {
        self.failures.push(Failure {
            mark: mark.to_owned(),
            how: How::Panic,
        });
        self
    }

    /// Mangle the blocks that hold a mark. Called by the reading.
    pub(crate) fn fail_marked(&self, blocks: &mut [Block]) {
        for block in blocks {
            for failure in &self.failures {
                if !block.text.contains(&failure.mark) {
                    continue;
                }
                match failure.how {
                    How::Panic => panic!("a test mark makes reading panic: {:?}", failure.mark),
                    How::Swap => {
                        let at = block.text.find(&failure.mark).expect("it holds the mark");
                        swap_differing(&mut block.text, at);
                    }
                }
            }
        }
    }
}

/// Swaps the first two adjacent characters that differ at or after byte `at`,
/// so the length stays and the text no longer prints back as itself, with the
/// first difference at the mark.
fn swap_differing(text: &mut String, at: usize) {
    let chars: Vec<(usize, char)> = text[at..].char_indices().collect();
    if let Some(i) = chars.windows(2).position(|pair| pair[0].1 != pair[1].1) {
        let (first, second) = (chars[i], chars[i + 1]);
        let (from, to) = (at + first.0, at + second.0 + second.1.len_utf8());
        text.replace_range(from..to, &format!("{}{}", second.1, first.1));
    }
}
