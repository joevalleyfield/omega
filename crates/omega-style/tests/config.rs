//! Slice 3 of `tasks/open/261129-stage-1-styles.md`: C1 (the hash), C2 (what a
//! config fixes) and the rule that an unknown key or value makes it unusable.

use omega_style::{Config, ConfigError, Format, Hash, Value, known_choices};

const COMMONMARK: &str = include_str!("../../../docs/styles/drafts/community-commonmark.toml");
const RST: &str = include_str!("../../../docs/styles/drafts/community-rst.toml");

fn parse(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// The key a config is refused for.
fn refused(text: &str) -> String {
    match Config::parse(text) {
        Err(ConfigError::Unusable { key, .. }) => key,
        other => panic!("expected an unusable config, got {other:?}\n{text}"),
    }
}

const SMALL: &str = "\
schema = 0
format = \"md\"
flavor = \"gfm\"

[fixed]
bullet = \"-\"
final-newline = true
";

/// C1. The hash is SHA-256 of the canonical JSON, computed here outside Ω:
/// `printf '%s' '{"fixed":{...},...}' | shasum -a 256`.
#[test]
fn the_hash_is_of_the_canonical_json() {
    assert_eq!(
        parse(SMALL).hash().to_string(),
        "sha256:d092ed4310250b8df4c9828b5af49542bb39e8c8cc39575ee5302f501f786f59"
    );
    let written = parse(SMALL).hash().to_string();
    assert_eq!(Hash::parse(&written), Some(parse(SMALL).hash()));
}

/// C1. Comments, layout, key order and TOML's ways of writing the same data
/// don't change the hash.
#[test]
fn how_a_config_is_written_does_not_change_its_hash() {
    let rewritten = "\
# a comment
flavor   = 'gfm'          # literal string
fixed = { final-newline = true, \"bullet\" = \"\\u002d\" }
format = \"md\"
schema = 0x0
";
    assert_eq!(parse(rewritten).hash(), parse(SMALL).hash());
    assert_eq!(
        parse(&SMALL.replace('\n', "\r\n")).hash(),
        parse(SMALL).hash()
    );
    for draft in [COMMONMARK, RST] {
        let bare: String = draft
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| format!("{line}\n\n"))
            .collect();
        assert_eq!(parse(&bare).hash(), parse(draft).hash());
    }
}

/// C1. Any change to a key or a value changes the hash, and no default is
/// filled in before hashing.
#[test]
fn what_a_config_says_changes_its_hash() {
    let changed = [
        SMALL.replace("\"gfm\"", "\"commonmark\""),
        SMALL.replace("\"-\"", "\"*\""),
        SMALL.replace("= true", "= false"),
        SMALL.replace("bullet =", "adjacent-bullet ="),
        SMALL.replace("final-newline = true\n", ""),
        format!("{SMALL}line-wrap = \"preserve\"\n"),
        format!("{SMALL}[formatter]\nname = \"f\"\nversion = \"1\"\n"),
        format!("{SMALL}[formatter]\nname = \"f\"\nversion = \"2\"\n"),
        format!("{SMALL}[formatter]\nname = \"f\"\nversion = \"1\"\noptions = {{}}\n"),
        format!("{SMALL}[formatter]\nname = \"f\"\nversion = \"1\"\noptions = {{ w = 80 }}\n"),
    ];
    let mut hashes: Vec<Hash> = changed.iter().map(|text| parse(text).hash()).collect();
    hashes.push(parse(SMALL).hash());
    let count = hashes.len();
    hashes.sort();
    hashes.dedup();
    assert_eq!(hashes.len(), count);

    let order = |first: &str, second: &str| {
        let level = |c: &str| format!("{{ char = \"{c}\", overline = false }}");
        let list = format!("[{}, {}]", level(first), level(second));
        parse(&format!(
            "schema = 0\nformat = \"rst\"\nflavor = \"docutils\"\n\
             [fixed]\nsection-adornment = {list}\n"
        ))
        .hash()
    };
    assert_ne!(order("=", "-"), order("-", "="), "array order has meaning");
}

/// C2. A config says which choices it fixes; all others are free.
#[test]
fn a_choice_that_is_not_listed_is_free() {
    let small = parse(SMALL);
    let fixed: Vec<&str> = small.fixed_choices().map(|(name, _)| name).collect();
    assert_eq!(fixed, ["bullet", "final-newline"]);
    assert_eq!(small.fixed("bullet"), Some(&Value::String("-".into())));
    for name in known_choices(Format::Markdown) {
        assert_eq!(small.fixed(name).is_some(), fixed.contains(&name), "{name}");
    }

    let nothing = parse("schema = 0\nformat = \"md\"\nflavor = \"pandoc\"\n");
    assert_eq!(nothing.fixed_choices().count(), 0);
}

#[test]
fn the_drafts_are_usable() {
    let md = parse(COMMONMARK);
    assert_eq!((md.format(), md.flavor()), (Format::Markdown, "commonmark"));
    assert_eq!(md.fixed_choices().count(), 16);
    assert!(md.formatter().is_none());
    let rst = parse(RST);
    assert_eq!((rst.format(), rst.flavor()), (Format::Rst, "docutils"));
    assert_eq!(rst.fixed_choices().count(), 10);
    assert_eq!(rst.fixed("heading-form"), None);
}

#[test]
fn an_unknown_key_or_value_makes_a_config_unusable() {
    let with = |line: &str| format!("{SMALL}{line}\n");
    let rst = |line: &str| {
        format!("schema = 0\nformat = \"rst\"\nflavor = \"docutils\"\n[fixed]\n{line}\n")
    };
    for (text, key) in [
        (SMALL.replace("schema = 0", "schema = 1"), "schema"),
        (SMALL.replace("schema = 0", "schema = \"0\""), "schema"),
        (SMALL.replace("schema = 0\n", ""), "schema"),
        (SMALL.replace("\"md\"", "\"adoc\""), "format"),
        (SMALL.replace("format = \"md\"\n", ""), "format"),
        (SMALL.replace("\"gfm\"", "\"myst\""), "flavor"),
        (SMALL.replace("\"gfm\"", "\"docutils\""), "flavor"),
        (format!("name = \"x\"\n{SMALL}"), "name"),
        (with("bulet = \"-\""), "fixed.bulet"),
        (with("transition = \"----\""), "fixed.transition"),
        (with("adjacent-bullet = \"o\""), "fixed.adjacent-bullet"),
        (with("heading-form = 1"), "fixed.heading-form"),
        (with("thematic-break = \"--\""), "fixed.thematic-break"),
        (with("thematic-break = \"-*-\""), "fixed.thematic-break"),
        (with("line-wrap = 80"), "fixed.line-wrap"),
        (
            with("spaces-after-list-marker = 5"),
            "fixed.spaces-after-list-marker",
        ),
        (
            with("blank-lines-between-blocks = 0"),
            "fixed.blank-lines-between-blocks",
        ),
        (
            with("blank-lines-between-blocks = 1.0"),
            "fixed.blank-lines-between-blocks",
        ),
        (with("[formatter]\nname = \"f\""), "formatter.version"),
        (
            with("[formatter]\nname = \"f\"\nversion = \"1\"\nx = 1"),
            "formatter.x",
        ),
        (
            with("[formatter]\nname = \"f\"\nversion = \"1\"\noptions = { n = 9007199254740992 }"),
            "formatter.options.n",
        ),
        (rst("emphasis-marker = \"*\""), "fixed.emphasis-marker"),
        (rst("transition = \"---\""), "fixed.transition"),
        (
            rst("section-adornment = [{ char = \"=\" }]"),
            "fixed.section-adornment",
        ),
        (
            rst("section-adornment = [{ char = \"=\", overline = true, x = 1 }]"),
            "fixed.section-adornment",
        ),
    ] {
        assert_eq!(refused(&text), key, "{text}");
    }
    assert!(matches!(
        Config::parse("schema = "),
        Err(ConfigError::Toml(_))
    ));
}
