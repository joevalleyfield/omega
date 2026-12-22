//! C3 of `tasks/open/261129-stage-1-styles.md`: a selector resolves project,
//! then user, then built-in, and an unknown one is reported.

use std::fs;
use std::path::PathBuf;

use omega_style::{Config, Layer, ResolveError, Store, unnameable};

fn config(bullet: &str) -> String {
    format!("schema = 0\nformat = \"md\"\nflavor = \"gfm\"\n[fixed]\nbullet = \"{bullet}\"\n")
}

const BUILT_IN: &[(&str, &str)] = &[
    (
        "all",
        "schema = 0\nformat = \"md\"\nflavor = \"gfm\"\n[fixed]\nbullet = \"+\"\n",
    ),
    (
        "shipped@1.0",
        "schema = 0\nformat = \"md\"\nflavor = \"gfm\"\n",
    ),
];

/// A store in a directory of its own, removed on drop.
struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("project")).unwrap();
        fs::create_dir_all(root.join("user")).unwrap();
        Self(root)
    }

    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).unwrap();
    }

    fn store(&self) -> Store {
        Store::new(Some(self.0.join("project")), Some(self.0.join("user"))).with_built_in(BUILT_IN)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn found(store: &Store, selector: &str) -> (String, Layer, String) {
    let resolved = store.resolve(selector).unwrap_or_else(|e| panic!("{e}"));
    let bullet = format!("{:?}", resolved.config.fixed("bullet"));
    (resolved.name, resolved.layer, bullet)
}

#[test]
fn project_comes_before_user_and_user_before_built_in() {
    let fixture = Fixture::new("order");
    let store = fixture.store();
    assert_eq!(found(&store, "all").1, Layer::BuiltIn);
    fixture.write("user/all.toml", &config("*"));
    assert_eq!(found(&store, "all").1, Layer::User);
    fixture.write("project/all.toml", &config("-"));
    let (name, layer, bullet) = found(&store, "all");
    assert_eq!((name.as_str(), layer), ("all", Layer::Project));
    assert!(bullet.contains("\"-\""), "{bullet}");
    assert_eq!(found(&store, "shipped@1.0").1, Layer::BuiltIn);
}

#[test]
fn a_stored_hash_finds_its_config_under_any_name() {
    let fixture = Fixture::new("hash");
    let store = fixture.store();
    fixture.write("user/mine.toml", &config("*"));
    fixture.write("project/broken.toml", "schema = 9");
    let hash = store.resolve("mine").unwrap().config.hash().to_string();
    assert_eq!(found(&store, &hash).0, "mine");
    // A name that now means something else doesn't capture the hash.
    fixture.write("project/mine.toml", &config("-"));
    assert_eq!(found(&store, &hash).1, Layer::User);
    // The same data in two layers: the first layer is reported.
    fixture.write("project/twin.toml", &config("*"));
    assert_eq!(found(&store, &hash).1, Layer::Project);

    let absent = format!("sha256:{}", "0".repeat(64));
    let error = store.resolve(&absent).unwrap_err();
    assert!(matches!(&error, ResolveError::Unknown { unusable, .. } if unusable.len() == 1));
    assert!(error.to_string().contains("broken.toml"), "{error}");
}

#[test]
fn an_unknown_selector_is_reported() {
    let fixture = Fixture::new("unknown");
    fixture.write("project/Upper.toml", &config("-"));
    fixture.write("project/all 2.toml", &config("-"));
    let store = fixture.store();
    let error = store.resolve("nowhere").unwrap_err();
    assert_eq!(error.to_string(), "unknown style `nowhere`");
    for selector in ["Upper", "../user/all", "", "sha256:abc", "all 2"] {
        assert!(
            matches!(store.resolve(selector), Err(ResolveError::Malformed(_))),
            "{selector:?}"
        );
    }
    assert!(matches!(store.resolve("auto"), Err(ResolveError::Auto)));
    // Directories that don't exist, or aren't given, are empty.
    let missing = Store::new(Some(fixture.0.join("none")), None);
    assert!(matches!(
        missing.resolve("all"),
        Err(ResolveError::Unknown { .. })
    ));
}

/// Falling through would give the name another meaning than the project's.
#[test]
fn an_unusable_config_is_reported_and_not_passed_over() {
    let fixture = Fixture::new("unusable");
    fixture.write("project/all.toml", "schema = 9");
    let error = fixture.store().resolve("all").unwrap_err();
    assert!(matches!(error, ResolveError::Unusable { .. }), "{error}");
    assert!(error.to_string().contains("`schema`"), "{error}");
}

/// The accepted drafts come with Ω under their file names, and pass the
/// conditions a config must meet to be named.
#[test]
fn the_accepted_drafts_are_built_in_and_nameable() {
    let store = Store::new(None, None);
    for name in ["community-commonmark", "community-rst"] {
        let resolved = store.resolve(name).unwrap();
        assert_eq!(resolved.layer, Layer::BuiltIn);
        assert_eq!(unnameable(&resolved.config), Vec::<String>::new());
    }
    assert_eq!(store.candidates().unwrap().len(), 2);
}

#[test]
fn candidates_take_each_name_from_its_first_layer() {
    let fixture = Fixture::new("candidates");
    fixture.write("project/all.toml", "schema = 9");
    fixture.write("user/all.toml", &config("*"));
    fixture.write("user/mine.toml", &config("*"));
    let found: Vec<(String, Layer, bool)> = fixture
        .store()
        .candidates()
        .unwrap()
        .into_iter()
        .map(|c| (c.name, c.layer, c.config.is_ok()))
        .collect();
    let row = |name: &str, layer, ok| (name.to_owned(), layer, ok);
    assert_eq!(
        found,
        [
            row("all", Layer::Project, false),
            row("mine", Layer::User, true),
            row("shipped@1.0", Layer::BuiltIn, true),
        ]
    );
}

#[test]
fn a_config_the_tests_do_not_cover_is_not_nameable() {
    let why = |rest: &str| {
        let text = format!("schema = 0\nformat = \"md\"\n{rest}");
        unnameable(&Config::parse(&text).unwrap()).join("; ")
    };
    let md = |fixed: &str| why(&format!("flavor = \"commonmark\"\n[fixed]\n{fixed}\n"));
    assert_eq!(md("bullet = \"*\"\nadjacent-bullet = \"-\""), "");
    for (fixed, expected) in [
        ("heading-form = \"setext\"", "no test covers"),
        ("final-newline = false", "no test covers"),
        ("blank-lines-between-blocks = 7", "no test covers"),
        ("thematic-break = \"-----\"", "no test covers"),
        ("adjacent-bullet = \"*\"", "does nothing without"),
        ("bullet = \"*\"\nadjacent-bullet = \"*\"", "is the same as"),
    ] {
        assert!(md(fixed).contains(expected), "{fixed}: {}", md(fixed));
    }
    assert!(why("flavor = \"gfm\"\n").contains("gfm style"));
    let formatted =
        why("flavor = \"commonmark\"\n[formatter]\nname = \"panache\"\nversion = \"1\"\n");
    assert!(formatted.contains("no proof"), "{formatted}");
}
