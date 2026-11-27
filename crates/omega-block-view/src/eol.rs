//! Line endings for text that comes from a text box (README, "Line endings").
//!
//! A browser's text box gives every line break back as `\n`, so the page works
//! on `\n` alone and the endings are restored here, from the text the edit
//! replaces.

/// The most line comparisons spent on matching the changed lines of a file
/// with mixed endings. Past it they are paired in order.
const MATCH_LIMIT: usize = 4_000_000;

/// A line's content and its ending: CRLF, `\n`, `\r`, or nothing for a last
/// line without one.
type Line<'a> = (&'a str, &'a str);

fn lines(mut text: &str) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    while let Some(at) = text.find(['\r', '\n']) {
        let length = if text[at..].starts_with("\r\n") { 2 } else { 1 };
        out.push((&text[..at], &text[at..at + length]));
        text = &text[at + length..];
    }
    if !text.is_empty() {
        out.push((text, ""));
    }
    out
}

/// The first line ending in `text`, or `\n` when it has none.
pub fn first_ending(text: &str) -> &str {
    lines(text)
        .first()
        .map(|l| l.1)
        .filter(|e| !e.is_empty())
        .unwrap_or("\n")
}

/// `typed`, written over `old`, with line endings restored. A line left alone
/// keeps its ending, and so does a changed one (changed lines that are next to
/// each other are paired in order). A new line takes the ending of the line
/// before it, or `fallback` when it is the first.
pub fn restore(old: &str, typed: &str, fallback: &str) -> String {
    let typed = typed.replace("\r\n", "\n").replace('\r', "\n");
    let before = lines(old);
    let mut kinds = before.iter().map(|l| l.1).filter(|e| !e.is_empty());
    let first = kinds.next().unwrap_or(fallback);
    if kinds.all(|e| e == first) {
        return typed.replace('\n', first);
    }
    let after = lines(&typed);
    let mut out = String::with_capacity(typed.len() + after.len());
    let mut last = fallback;
    for ((content, ending), from) in after.iter().zip(counterparts(&before, &after)) {
        out.push_str(content);
        if !ending.is_empty() {
            last = from
                .map(|i| before[i].1)
                .filter(|e| !e.is_empty())
                .unwrap_or(last);
            out.push_str(last);
        }
    }
    out
}

/// For each line of `after`, the line of `before` it came from, if any.
fn counterparts(before: &[Line], after: &[Line]) -> Vec<Option<usize>> {
    let same = |a: &Line, b: &Line| a.0 == b.0 && a.1.is_empty() == b.1.is_empty();
    let head = before
        .iter()
        .zip(after)
        .take_while(|(a, b)| same(a, b))
        .count();
    let tail = before[head..]
        .iter()
        .rev()
        .zip(after[head..].iter().rev())
        .take_while(|(a, b)| same(a, b))
        .count();
    let mut out = vec![None; after.len()];
    for (i, from) in out.iter_mut().take(head).enumerate() {
        *from = Some(i);
    }
    for i in 0..tail {
        out[after.len() - 1 - i] = Some(before.len() - 1 - i);
    }
    let (old, new) = (
        &before[head..before.len() - tail],
        &after[head..after.len() - tail],
    );
    // The lines left alone between the first change and the last: a longest
    // common subsequence of the two middles.
    let mut kept = Vec::new();
    if old.len().saturating_mul(new.len()) <= MATCH_LIMIT {
        let width = new.len() + 1;
        let mut length = vec![0u32; (old.len() + 1) * width];
        for i in (0..old.len()).rev() {
            for j in (0..new.len()).rev() {
                length[i * width + j] = if same(&old[i], &new[j]) {
                    length[(i + 1) * width + j + 1] + 1
                } else {
                    length[(i + 1) * width + j].max(length[i * width + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < old.len() && j < new.len() {
            if same(&old[i], &new[j]) {
                kept.push((i, j));
                i += 1;
                j += 1;
            } else if length[(i + 1) * width + j] >= length[i * width + j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    kept.push((old.len(), new.len()));
    let (mut i, mut j) = (0, 0);
    for (next_i, next_j) in kept {
        for k in 0..(next_i - i).min(next_j - j) {
            out[head + j + k] = Some(head + i + k);
        }
        if next_j < new.len() {
            out[head + next_j] = Some(head + next_i);
        }
        (i, j) = (next_i + 1, next_j + 1);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lf(text: &str) -> String {
        text.replace("\r\n", "\n").replace('\r', "\n")
    }

    const MIXED: &str = "a\r\nb\nc\rd\r\n\r\ne\nlast";

    #[test]
    fn text_sent_back_unchanged_is_the_old_text() {
        for old in [
            "",
            "a",
            "a\n",
            "a\r\n\r\nb\r\n",
            "a\r\n\r\nb",
            "a\rb\r",
            MIXED,
            "\n\r\n\n\r\n",
            "\r\r\n\n",
        ] {
            assert_eq!(restore(old, &lf(old), "\n"), old, "{old:?}");
        }
    }

    #[test]
    fn a_changed_line_keeps_its_ending() {
        let typed = lf(MIXED).replace('b', "B!");
        assert_eq!(restore(MIXED, &typed, "\n"), MIXED.replace('b', "B!"));
        // Two changes apart, with untouched lines between them.
        let typed = lf(MIXED).replace('a', "A").replace('e', "E");
        let want = MIXED.replace('a', "A").replace('e', "E");
        assert_eq!(restore(MIXED, &typed, "\n"), want);
    }

    #[test]
    fn a_new_line_takes_the_ending_of_the_line_before_it() {
        let typed = lf(MIXED).replace("b\n", "b\nnew\n");
        let want = MIXED.replace("b\n", "b\nnew\n");
        assert_eq!(restore(MIXED, &typed, "\r\n"), want);
        assert_eq!(restore("a\r\nb\r\n", "a\nx\nb\n", "\n"), "a\r\nx\r\nb\r\n");
        // First in the stretch: the fallback, here the file's.
        assert_eq!(restore("one", "one\ntwo", "\r\n"), "one\r\ntwo");
        assert_eq!(restore("", "a\n", "\n"), "a\n");
    }

    #[test]
    fn removing_lines_keeps_the_other_endings() {
        let typed = lf(MIXED).replace("b\n", "");
        assert_eq!(restore(MIXED, &typed, "\n"), MIXED.replace("b\n", ""));
    }

    #[test]
    fn a_final_line_ending_comes_and_goes_only_with_the_edit() {
        assert_eq!(restore("a\r\nb", "a\nb\n", "\n"), "a\r\nb\r\n");
        assert_eq!(restore("a\r\nb\r\n", "a\nb", "\n"), "a\r\nb");
        assert_eq!(
            restore(MIXED, &format!("{}\n", lf(MIXED)), "\n"),
            format!("{MIXED}\n")
        );
    }

    #[test]
    fn carriage_returns_typed_in_are_line_breaks_like_any_other() {
        assert_eq!(restore("a\nb\n", "a\r\nx\rb\n", "\n"), "a\nx\nb\n");
    }

    #[test]
    fn past_the_limit_changed_lines_are_paired_in_order() {
        let old = format!("{}z\n", "x\r\n".repeat(2100));
        let typed = format!("A\n{}B\n", "x\n".repeat(2099));
        let want = format!("A\r\n{}B\n", "x\r\n".repeat(2099));
        assert_eq!(restore(&old, &typed, "\n"), want);
    }

    #[test]
    fn the_first_ending_is_the_files() {
        assert_eq!(first_ending("a\r\nb\n"), "\r\n");
        assert_eq!(first_ending("a"), "\n");
    }
}
