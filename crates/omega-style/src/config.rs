//! One style config: its schema, what it fixes and its identity.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use sha2::{Digest, Sha256};

/// The largest integer RFC 8785 writes exactly (it formats numbers as IEEE
/// 754 doubles).
const MAX_INTEGER: i64 = (1 << 53) - 1;

/// The format a style applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Rst,
}

impl Format {
    fn flavors(self) -> &'static [&'static str] {
        match self {
            Self::Markdown => &["commonmark", "gfm", "pandoc"],
            Self::Rst => &["docutils"],
        }
    }
}

/// A value a config may hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    String(String),
    Integer(i64),
    Bool(bool),
    Array(Vec<Value>),
    Table(BTreeMap<String, Value>),
}

/// The external formatter a style is to be proven against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formatter {
    pub name: String,
    pub version: String,
    /// The formatter's own settings. Ω hashes them and doesn't read them.
    pub options: BTreeMap<String, Value>,
}

/// A config's identity: the SHA-256 of its data in canonical JSON. Written
/// `sha256:` and 64 lowercase hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, std::hash::Hash)]
pub struct Hash([u8; 32]);

impl Hash {
    /// Read the written form back. `None` if `text` isn't one.
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix("sha256:")?.as_bytes();
        if hex.len() != 64 {
            return None;
        }
        let digit = |c: u8| match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            _ => None,
        };
        let mut bytes = [0; 32];
        for (byte, pair) in bytes.iter_mut().zip(hex.as_chunks::<2>().0) {
            *byte = digit(pair[0])? << 4 | digit(pair[1])?;
        }
        Some(Self(bytes))
    }
}

impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("sha256:")?;
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// Why a config can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// The text isn't TOML.
    Toml(String),
    /// The TOML holds a key or value Ω doesn't know, or lacks a required one.
    /// `key` is its dotted path.
    Unusable { key: String, problem: String },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(problem) => write!(f, "not TOML: {problem}"),
            Self::Unusable { key, problem } => write!(f, "`{key}`: {problem}"),
        }
    }
}

impl std::error::Error for ConfigError {}

/// A usable style config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    format: Format,
    flavor: &'static str,
    fixed: BTreeMap<String, Value>,
    formatter: Option<Formatter>,
    hash: Hash,
}

impl Config {
    /// Read a config from TOML. Any key or value Ω doesn't know makes the
    /// whole config unusable.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let table: toml::Table = text
            .parse()
            .map_err(|e: toml::de::Error| ConfigError::Toml(e.to_string().trim().to_owned()))?;
        let mut data = read_table(table, "")?;
        // Over everything as written, so before any key is taken out.
        let hash = hash(&data);

        match data.remove("schema") {
            Some(Value::Integer(0)) => {}
            Some(_) => return Err(unusable("schema", "the only known version is 0")),
            None => return Err(unusable("schema", "missing")),
        }
        let format = match take_string(&mut data, "", "format")?.as_str() {
            "md" => Format::Markdown,
            "rst" => Format::Rst,
            _ => return Err(unusable("format", "expected \"md\" or \"rst\"")),
        };
        let named = take_string(&mut data, "", "flavor")?;
        let flavor = format
            .flavors()
            .iter()
            .copied()
            .find(|&known| known == named)
            .ok_or_else(|| unusable("flavor", "not a flavor of this format"))?;
        let fixed = match data.remove("fixed") {
            Some(Value::Table(fixed)) => fixed,
            Some(_) => return Err(unusable("fixed", "expected a table")),
            None => BTreeMap::new(),
        };
        for (name, value) in &fixed {
            let key = format!("fixed.{name}");
            let Some(rule) = rules(format).find(|(known, _)| known == name) else {
                return Err(unusable(&key, "not a choice of this format"));
            };
            if !rule.1.accepts(value) {
                return Err(unusable(&key, "not a value of this choice"));
            }
        }
        let formatter = data.remove("formatter").map(read_formatter).transpose()?;
        if let Some(key) = data.keys().next() {
            return Err(unusable(key, "unknown key"));
        }
        Ok(Self {
            format,
            flavor,
            fixed,
            formatter,
            hash,
        })
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn flavor(&self) -> &'static str {
        self.flavor
    }

    pub fn hash(&self) -> Hash {
        self.hash
    }

    pub fn formatter(&self) -> Option<&Formatter> {
        self.formatter.as_ref()
    }

    /// The value the style fixes for the choice named `choice`, or `None`
    /// where it leaves the choice free.
    pub fn fixed(&self, choice: &str) -> Option<&Value> {
        self.fixed.get(choice)
    }

    /// Every choice the style fixes, in name order.
    pub fn fixed_choices(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.fixed
            .iter()
            .map(|(name, value)| (name.as_str(), value))
    }
}

/// The names of the choices a config for `format` may fix.
pub fn known_choices(format: Format) -> impl Iterator<Item = &'static str> {
    rules(format).map(|(name, _)| name)
}

/// The values a choice takes.
#[derive(Debug, Clone, Copy)]
enum Rule {
    OneOf(&'static [&'static str]),
    Bool,
    Integer(i64, i64),
    /// A CommonMark thematic break without the space around it.
    ThematicBreak,
    /// An rST transition: four or more of one punctuation character.
    Transition,
    /// A list, by section level, of `{ char, overline }` tables.
    Adornments,
}

impl Rule {
    fn accepts(self, value: &Value) -> bool {
        match (self, value) {
            (Self::OneOf(known), Value::String(s)) => known.contains(&s.as_str()),
            (Self::Bool, Value::Bool(_)) => true,
            (Self::Integer(low, high), Value::Integer(n)) => (low..=high).contains(n),
            (Self::ThematicBreak, Value::String(s)) => {
                let marks: Vec<char> = s.chars().filter(|&c| c != ' ' && c != '\t').collect();
                s.trim() == s
                    && marks.len() >= 3
                    && matches!(marks[0], '-' | '*' | '_')
                    && marks.iter().all(|&c| c == marks[0])
            }
            (Self::Transition, Value::String(s)) => s.chars().next().is_some_and(|mark| {
                s.len() >= 4 && mark.is_ascii_punctuation() && s.chars().all(|c| c == mark)
            }),
            (Self::Adornments, Value::Array(levels)) => levels.iter().all(is_adornment),
            _ => false,
        }
    }
}

fn is_adornment(value: &Value) -> bool {
    let Value::Table(table) = value else {
        return false;
    };
    let mark = matches!(table.get("char"), Some(Value::String(s))
        if s.len() == 1 && s.chars().all(|c| c.is_ascii_punctuation()));
    table.len() == 2 && mark && matches!(table.get("overline"), Some(Value::Bool(_)))
}

/// The choices of `format` and the values each takes. A name is the spelling
/// inventory's with hyphens; the spacing keys have no inventory entry yet.
fn rules(format: Format) -> impl Iterator<Item = (&'static str, Rule)> {
    use Rule::{Adornments, Bool, Integer, OneOf, ThematicBreak, Transition};
    const BULLET: Rule = OneOf(&["-", "+", "*"]);
    const RST_BULLET: Rule = OneOf(&["-", "+", "*", "•", "‣", "⁃"]);
    const DELIMITER: Rule = OneOf(&[".", ")"]);
    const RST_DELIMITER: Rule = OneOf(&[".", ")", "()"]);
    let own: &[(&str, Rule)] = match format {
        Format::Markdown => &[
            ("heading-form", OneOf(&["atx", "setext"])),
            ("atx-closing-hashes", Bool),
            ("bullet", BULLET),
            ("adjacent-bullet", BULLET),
            ("ordered-delimiter", DELIMITER),
            ("adjacent-ordered-delimiter", DELIMITER),
            ("emphasis-marker", OneOf(&["*", "_"])),
            ("strong-marker", OneOf(&["**", "__"])),
            (
                "code-block-form",
                OneOf(&["backtick-fence", "tilde-fence", "indented"]),
            ),
            ("thematic-break", ThematicBreak),
            ("hard-break", OneOf(&["backslash", "spaces"])),
        ],
        Format::Rst => &[
            ("section-adornment", Adornments),
            ("bullet", RST_BULLET),
            ("adjacent-bullet", RST_BULLET),
            ("ordered-delimiter", RST_DELIMITER),
            ("adjacent-ordered-delimiter", RST_DELIMITER),
            ("transition", Transition),
        ],
    };
    const SPACING: &[(&str, Rule)] = &[
        ("spaces-after-list-marker", Integer(1, 4)),
        ("blank-lines-between-blocks", Integer(1, MAX_INTEGER)),
        ("line-wrap", OneOf(&["preserve"])),
        ("line-ending", OneOf(&["lf", "crlf"])),
        ("final-newline", Bool),
    ];
    own.iter().chain(SPACING).copied()
}

fn unusable(key: &str, problem: &str) -> ConfigError {
    ConfigError::Unusable {
        key: key.to_owned(),
        problem: problem.to_owned(),
    }
}

fn path(at: &str, key: &str) -> String {
    if at.is_empty() {
        key.to_owned()
    } else {
        format!("{at}.{key}")
    }
}

fn read_table(table: toml::Table, at: &str) -> Result<BTreeMap<String, Value>, ConfigError> {
    table
        .into_iter()
        .map(|(key, value)| {
            let value = read_value(value, &path(at, &key))?;
            Ok((key, value))
        })
        .collect()
}

fn read_value(value: toml::Value, at: &str) -> Result<Value, ConfigError> {
    Ok(match value {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(n) if (-MAX_INTEGER..=MAX_INTEGER).contains(&n) => Value::Integer(n),
        toml::Value::Integer(_) => return Err(unusable(at, "integer out of range")),
        toml::Value::Boolean(b) => Value::Bool(b),
        toml::Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| read_value(item, at))
                .collect::<Result<_, _>>()?,
        ),
        toml::Value::Table(table) => Value::Table(read_table(table, at)?),
        toml::Value::Float(_) => return Err(unusable(at, "a float is not an allowed value")),
        toml::Value::Datetime(_) => return Err(unusable(at, "a date is not an allowed value")),
    })
}

fn take_string(
    table: &mut BTreeMap<String, Value>,
    at: &str,
    key: &str,
) -> Result<String, ConfigError> {
    match table.remove(key) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s),
        Some(_) => Err(unusable(&path(at, key), "expected a non-empty string")),
        None => Err(unusable(&path(at, key), "missing")),
    }
}

fn read_formatter(value: Value) -> Result<Formatter, ConfigError> {
    let Value::Table(mut table) = value else {
        return Err(unusable("formatter", "expected a table"));
    };
    let name = take_string(&mut table, "formatter", "name")?;
    let version = take_string(&mut table, "formatter", "version")?;
    let options = match table.remove("options") {
        Some(Value::Table(options)) => options,
        Some(_) => return Err(unusable("formatter.options", "expected a table")),
        None => BTreeMap::new(),
    };
    if let Some(key) = table.keys().next() {
        return Err(unusable(&path("formatter", key), "unknown key"));
    }
    Ok(Formatter {
        name,
        version,
        options,
    })
}

fn hash(data: &BTreeMap<String, Value>) -> Hash {
    let mut json = String::new();
    write_table(&mut json, data);
    Hash(Sha256::digest(json.as_bytes()).into())
}

/// RFC 8785: no space, object keys in UTF-16 code unit order, strings escaped
/// as ECMAScript's `JSON.stringify` does.
fn write_table(out: &mut String, table: &BTreeMap<String, Value>) {
    let mut entries: Vec<_> = table.iter().collect();
    entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    out.push('{');
    for (i, (key, value)) in entries.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_string(out, key);
        out.push(':');
        write_value(out, value);
    }
    out.push('}');
}

fn write_value(out: &mut String, value: &Value) {
    match value {
        Value::String(s) => write_string(out, s),
        Value::Integer(n) => out.push_str(&n.to_string()),
        Value::Bool(b) => out.push_str(&b.to_string()),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(out, item);
            }
            out.push(']');
        }
        Value::Table(table) => write_table(out, table),
    }
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_json_follows_rfc_8785() {
        let data = read_table(
            "z = [1, -2, true, {}]\n\"\u{fb33}\" = 0\n\"\u{1f600}\" = 0\n\
             a = \"q\\\" b\\\\ \\n \\u0001 \\u007f é\""
                .parse()
                .unwrap(),
            "",
        )
        .unwrap();
        let mut json = String::new();
        write_table(&mut json, &data);
        // By UTF-16 code units the surrogate pair of U+1F600 comes before
        // U+FB33, unlike by code points.
        assert_eq!(
            json,
            "{\"a\":\"q\\\" b\\\\ \\n \\u0001 \u{7f} é\",\"z\":[1,-2,true,{}],\
             \"\u{1f600}\":0,\"\u{fb33}\":0}"
        );
    }
}
