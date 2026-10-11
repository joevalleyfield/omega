//! Byte comparison with a human-readable first difference.

/// Bytes of context shown before the first difference.
const BEFORE: usize = 16;
/// Bytes of context shown from the first difference onward.
const AFTER: usize = 24;

/// Where and how a round trip's output first differs from its input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    /// Byte offset of the first difference. If one side is a prefix of the
    /// other, this is the shorter side's length.
    pub offset: usize,
    /// 1-based line of `offset` in the expected (original) bytes.
    pub line: usize,
    /// 1-based byte column of `offset` within that line.
    pub column: usize,
    /// Total length of the expected bytes.
    pub expected_len: usize,
    /// Total length of the actual bytes.
    pub actual_len: usize,
    /// Escaped context around `offset` in the expected bytes.
    pub expected: String,
    /// Escaped context around `offset` in the actual bytes.
    pub actual: String,
}

/// Compare `expected` (the original document) with `actual` (the round
/// trip's output). Returns `None` when they're byte-identical.
pub fn compare(expected: &[u8], actual: &[u8]) -> Option<Mismatch> {
    if expected == actual {
        return None;
    }
    let offset = expected
        .iter()
        .zip(actual)
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| expected.len().min(actual.len()));
    let before = &expected[..offset];
    let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
    let line_start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    Some(Mismatch {
        offset,
        line,
        column: offset - line_start + 1,
        expected_len: expected.len(),
        actual_len: actual.len(),
        expected: context(expected, offset),
        actual: context(actual, offset),
    })
}

/// Escaped bytes around `offset`, with `⟨` marking the offset itself so
/// invisible differences (CR, tab, trailing space) are visible.
fn context(bytes: &[u8], offset: usize) -> String {
    let start = offset.saturating_sub(BEFORE);
    let end = (offset + AFTER).min(bytes.len());
    let offset = offset.min(bytes.len());
    format!(
        "{}⟨{}",
        escape(&bytes[start..offset]),
        escape(&bytes[offset..end])
    )
}

fn escape(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .flat_map(char::escape_debug)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_bytes_have_no_mismatch() {
        assert_eq!(compare(b"same\n", b"same\n"), None);
    }

    #[test]
    fn reports_first_difference_with_line_and_column() {
        let m = compare(b"one\ntwo\nthree\n", b"one\ntwX\nthree\n").unwrap();
        assert_eq!((m.offset, m.line, m.column), (6, 2, 3));
    }

    #[test]
    fn crlf_versus_lf_is_visible() {
        let m = compare(b"a\r\nb", b"a\nb").unwrap();
        assert_eq!((m.offset, m.line, m.column), (1, 1, 2));
        assert_eq!(m.expected, "a⟨\\r\\nb");
        assert_eq!(m.actual, "a⟨\\nb");
    }

    #[test]
    fn missing_final_newline_is_reported_at_shorter_length() {
        let m = compare(b"text", b"text\n").unwrap();
        assert_eq!((m.offset, m.expected_len, m.actual_len), (4, 4, 5));
        assert_eq!(m.expected, "text⟨");
        assert_eq!(m.actual, "text⟨\\n");
    }

    #[test]
    fn empty_input_against_output() {
        let m = compare(b"", b"x").unwrap();
        assert_eq!((m.offset, m.line, m.column), (0, 1, 1));
    }

    #[test]
    fn context_is_bounded() {
        let long = vec![b'a'; 100];
        let mut changed = long.clone();
        changed[50] = b'b';
        let m = compare(&long, &changed).unwrap();
        assert_eq!(m.offset, 50);
        assert_eq!(m.expected.chars().count(), BEFORE + 1 + AFTER);
    }

    #[test]
    fn non_ascii_context_does_not_panic() {
        let m = compare("café ünïcode".as_bytes(), "café ünïcodX".as_bytes()).unwrap();
        assert_eq!(m.line, 1);
        assert!(m.expected.contains('⟨'));
    }
}
