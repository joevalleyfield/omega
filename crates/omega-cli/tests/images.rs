//! Images in every format (README, "Images"): what the front ends read, what
//! each view writes, and that one keeps its meaning across every pair of
//! formats and under writes.

use omega_core::{Embed, Id, Kind, NodeId, Project, Session, Spec, Tree, Via, merge3};
use omega_md::{CommonMark, Flavor, Gfm, Panache, Pandoc};
use omega_rst::{Rst, RstProjector};
use proptest::prelude::*;

type Rows = Vec<(usize, Kind, std::collections::BTreeMap<String, String>)>;

fn means(reader: &dyn Embed, text: &str) -> Rows {
    let tree = reader.embed(text);
    tree.check_reading(text.len()).unwrap();
    tree.semantic(text)
}

fn md(flavor: Flavor) -> Panache {
    Panache::new(flavor)
}

/// Each format a document can be written in: its name, projector and reader.
fn formats() -> Vec<(&'static str, &'static dyn Project, Box<dyn Embed>)> {
    let md = |flavor| Box::new(md(flavor));
    vec![
        ("rst", &RstProjector, Box::new(Rst)),
        ("commonmark", &CommonMark, md(Flavor::CommonMark)),
        ("gfm", &Gfm, md(Flavor::Gfm)),
        ("pandoc", &Pandoc, md(Flavor::Pandoc)),
    ]
}

fn view(reader: impl Embed, text: &str, writer: &dyn Project) -> String {
    Session::open(reader, text.to_owned()).view(writer)
}

/// The images of `text`, one a line: where each is and what it has, in its link
/// if that shows nothing else, and the kinds of what is opaque.
fn images(reader: &dyn Embed, text: &str) -> Vec<String> {
    let tree = reader.embed(text);
    tree.check_reading(text.len()).unwrap();
    let mut out = Vec::new();
    for id in tree.preorder() {
        let node = tree.node(id);
        if let Kind::Opaque { kind, .. } = &node.kind {
            out.push(kind.clone());
        }
        if node.kind != Kind::Image {
            continue;
        }
        let parent = tree.parent(id).unwrap();
        let mut said: Vec<String> = Vec::new();
        for (key, value) in &node.attrs {
            said.push(format!("{key}={value}"));
        }
        if tree.node(parent).kind == Kind::Link {
            let link = &tree.node(parent).attrs;
            let leads = link.get("target").or(link.get("reference")).unwrap();
            said.push(format!("-> {leads}"));
        }
        out.push(said.join(" "));
    }
    out
}

const MARKDOWN: &str = "\
# Tool ![logo](logo.png)

[![Build](build.svg)](https://ci.example.org) ![License](mit.svg \"MIT\")

![A *nice* window](<the window.png>)

Click ![gear](gear.png) or ![gear](other/gear.png).

- ![one](1.png)
";

const RST: &str = "\
.. omega:images

.. |logo| image:: logo.png
.. |Build| image:: build.svg
   :target: https://ci.example.org
.. omega:image title=\"MIT\"
.. |License| image:: mit.svg
.. |gear| image:: gear.png
.. |gear 2| image:: other/gear.png
   :alt: gear

Tool |logo|
===========

|Build| |License|

.. omega:image description=\"A *nice* window\"
.. image:: the\\ window.png
   :alt: A nice window

Click |gear| or |gear 2|.

- .. image:: 1.png
     :alt: one
";

#[test]
fn every_format_reads_and_writes_its_own_spelling() {
    let read = [
        "alt=logo target=logo.png",
        "alt=Build target=build.svg -> https://ci.example.org",
        "alt=License target=mit.svg title=MIT",
        "alt=A nice window description=A *nice* window target=the window.png",
        "alt=gear target=gear.png",
        "alt=gear target=other/gear.png",
        "alt=one target=1.png",
    ];
    assert_eq!(images(&Rst, RST), read);
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        let writer: &dyn Project = match flavor {
            Flavor::Gfm => &Gfm,
            _ => &CommonMark,
        };
        assert_eq!(images(&md(flavor), MARKDOWN), read);
        assert_eq!(view(md(flavor), MARKDOWN, &RstProjector), RST);
        assert_eq!(view(Rst, RST, writer), MARKDOWN);
    }
}

#[test]
fn pandoc_shows_the_text_of_an_image_alone_as_its_caption() {
    let pandoc = md(Flavor::Pandoc);
    let text = "![A pic](a.png)\n\n![A pic](a.png)\\ \n\n![](a.png)\n\nx ![A pic](a.png)\n";
    let read = [
        "alt=A pic caption=alt target=a.png",
        "alt=A pic target=a.png",
        "target=a.png",
        "alt=A pic target=a.png",
    ];
    assert_eq!(images(&pandoc, text), read);
    let rst = view(pandoc, text, &RstProjector);
    assert!(
        rst.contains(".. figure:: a.png\n   :alt: A pic\n\n   A pic\n"),
        "{rst}"
    );
    assert_eq!(images(&Rst, &rst), read);
    assert_eq!(view(Rst, &rst, &Pandoc), text);
    // Another flavor shows no caption, so a comment says there is one.
    let gfm = view(Rst, &rst, &Gfm);
    assert!(
        gfm.starts_with("![A pic](a.png)<!-- omega:image caption=\"alt\" -->\n"),
        "{gfm}"
    );
    // Its attributes, and markup that the caption shows.
    let text = "![A](a.png){width=50%}\n\n![*A*](a.png)\n";
    assert_eq!(
        images(&pandoc_reader(), text),
        [
            "alt=A attributes={width=50%} caption=alt target=a.png",
            "FIGURE"
        ]
    );
    let rst = view(pandoc_reader(), text, &RstProjector);
    assert_eq!(view(Rst, &rst, &Pandoc), text);
}

fn pandoc_reader() -> Panache {
    md(Flavor::Pandoc)
}

#[test]
fn an_option_of_rst_is_a_comment_beside_the_image() {
    let rst = "\
.. image:: a.png
   :alt: A
   :width: 50%
   :align: center

See |i|.

.. |i| image:: i.png
   :height: 1em
   :align: middle
";
    for (writer, reader) in [
        (&CommonMark as &dyn Project, md(Flavor::CommonMark)),
        (&Gfm, md(Flavor::Gfm)),
        (&Pandoc, md(Flavor::Pandoc)),
    ] {
        let text = view(Rst, rst, writer);
        assert!(
            text.starts_with(
                "![A](a.png)<!-- omega:image width=\"50%\" align=\"center\" -->\n\n\
                 See ![i](i.png)<!-- omega:image height=\"1em\" align=\"middle\" -->.\n"
            ),
            "{text}"
        );
        assert_eq!(means(&reader, &text), means(&Rst, rst));
        assert_eq!(view(reader, &text, &RstProjector), rst);
    }
    // A comment that says something else, or stands elsewhere, is a comment.
    for text in [
        "![A](a.png)<!-- omega:image size=\"3\" -->\n",
        "![A](a.png) <!-- omega:image width=\"3\" -->\n",
        "![A](a.png \"T\")<!-- omega:image title=\"U\" -->\n",
        "A<!-- omega:image width=\"3\" -->\n",
    ] {
        let read = images(&md(Flavor::Gfm), text);
        assert_eq!(read.last().unwrap(), "INLINE_HTML", "{text}");
    }
}

#[test]
fn an_image_by_name_follows_its_definition() {
    let text = "![Docs][d] and [![d]][u]\n\n[d]: d.svg \"T\"\n[u]: http://u\n";
    for flavor in Flavor::ALL {
        let writer = match flavor {
            Flavor::CommonMark => &CommonMark as &dyn Project,
            Flavor::Gfm => &Gfm,
            Flavor::Pandoc => &Pandoc,
        };
        assert_eq!(
            images(&md(flavor), text),
            ["alt=Docs reference=d", "alt=d reference=d -> u"]
        );
        let rst = view(md(flavor), text, &RstProjector);
        assert!(
            rst.contains(
                ".. omega:image reference=\"d\" address=\"d.svg\"\n.. |Docs| image:: d.svg\n"
            ),
            "{rst}"
        );
        assert_eq!(view(Rst, &rst, writer), text);
        // Changed in the list, it is an image of its own.
        let edited = rst.replace(".. |Docs| image:: d.svg", ".. |Docs| image:: e.svg");
        assert!(view(Rst, &edited, writer).starts_with("![Docs](e.svg) and"));
    }
    // One that nothing defines stays as it is.
    assert_eq!(
        images(&md(Flavor::Pandoc), "![a][b]\n"),
        ["UNRESOLVED_REFERENCE"]
    );
}

#[test]
fn a_substitution_is_read_as_docutils_resolves_it() {
    let read = |text: &str| images(&Rst, text).join(", ");
    let image = "SUBSTITUTION_DEFINITION";
    let definition = "\n\n.. |A b| image:: a.png\n";
    for reference in ["|A b|", "|a B|", "|A\nb|"] {
        assert_eq!(
            read(&format!("{reference}{definition}")),
            format!("alt=A b target=a.png, {image}")
        );
    }
    // A name of its own letter case comes first; two alike are none.
    let two =
        "|x| |X| |Y|\n\n.. |x| image:: a\n.. |X| image:: b\n.. |y| image:: c\n.. |y| image:: d\n";
    assert_eq!(
        read(two),
        format!(
            "alt=x target=a, alt=X target=b, SUBSTITUTION_REFERENCE, {}",
            [image; 4].join(", ")
        )
    );
    // A name that text Ω doesn't look into also defines, a reference that is a
    // link too, and a definition that is no image.
    for text in [
        "|x|\n\n.. |x| image:: a\n\n.. container::\n\n   .. |x| image:: b\n",
        "|x|_\n\n.. |x| image:: a\n\n.. _x: http://x\n",
        "|x|\n\n.. |x| replace:: a\n",
        "|x|\n\n.. |x| image:: a\n   :width: wide\n",
        "|x|\n\n.. |x| image:: a\n   :target: nowhere_\n",
    ] {
        assert!(!read(text).contains("target="), "{text}: {}", read(text));
    }
}

#[test]
fn a_list_is_one_only_under_its_comment() {
    let list = ".. omega:images\n\n.. |x| image:: a.png\n";
    assert_eq!(images(&Rst, list), [""; 0]);
    assert_eq!(means(&Rst, list).len(), 1);
    // What isn't an image ends it, and is what it would be anywhere.
    let text = format!("{list}.. |y| replace:: b\n.. |z| image:: c.png\n\n|x| |z|\n");
    assert_eq!(
        images(&Rst, &text),
        [
            "SUBSTITUTION_DEFINITION",
            "SUBSTITUTION_DEFINITION",
            "alt=x target=a.png",
            "alt=z target=c.png"
        ]
    );
    assert_eq!(images(&Rst, ".. omega:images\n\nx\n"), ["COMMENT"]);
    let text = ".. omega:image title=\"T\"\n\nx\n";
    assert_eq!(images(&Rst, text), ["COMMENT"]);
}

#[test]
fn the_view_uses_the_definitions_that_are_there() {
    let rst = "See |logo|.\n\n.. |logo| image::  logo.png\n   :alt: The logo\n";
    let markdown = view(Rst, rst, &Gfm);
    assert!(markdown.starts_with("See ![The logo](logo.png).\n"));
    assert_eq!(
        view(md(Flavor::Gfm), &markdown, &RstProjector),
        rst.to_owned()
    );
}

// Writes.

fn row(session: &Session<impl Embed>, n: usize) -> Id {
    session.id(session.tree().preorder()[n])
}

/// The ID of the `n`th node of `kind`.
fn nth(session: &Session<impl Embed>, kind: &Kind, n: usize) -> Id {
    let tree = session.tree();
    let is = |id: &NodeId| tree.node(*id).kind == *kind;
    session.id(tree.preorder().into_iter().filter(is).nth(n).unwrap())
}

const PAGE: &str = "\
See |logo| here
and |Build|, *so*.

.. Image::  win.png
     :WIDTH: 50%
     :alt: Old window

End.

.. |logo| image:: l.png
.. |Build| image::   k.svg
   :target: http://ci
";

/// `text` after the paragraph `n` is put through the `flavor` view with `from`
/// as `to`.
fn put_rst(text: &str, n: usize, from: &str, to: &str) -> String {
    let mut out = Vec::new();
    for (writer, reader) in [
        (&CommonMark as &dyn Project, md(Flavor::CommonMark)),
        (&Gfm, md(Flavor::Gfm)),
        (&Pandoc, md(Flavor::Pandoc)),
    ] {
        let via = Via {
            reader: &reader,
            writer,
        };
        let mut session = Session::open(Rst, text.to_owned());
        let id = nth(&session, &Kind::Paragraph, n);
        let shown = session.view_blocks(&[id], via).unwrap();
        assert!(shown.contains(from), "{shown}");
        let content = shown.replacen(from, to, 1);
        session.put(id, &content, via, &RstProjector).unwrap();
        out.push(session.flush().to_owned());
    }
    out.dedup();
    assert_eq!(out.len(), 1, "{out:?}");
    out.remove(0)
}

#[test]
fn an_edit_through_a_view_changes_only_what_was_edited() {
    // The text beside images: their definitions stand.
    assert_eq!(
        put_rst(PAGE, 0, "here", "there"),
        PAGE.replace("here", "there")
    );
    // A directive keeps its other lines, their order and their spelling.
    assert_eq!(put_rst(PAGE, 1, "Old", "New"), PAGE.replace("Old", "New"));
    assert_eq!(
        put_rst(PAGE, 1, "win.png", "door.png"),
        PAGE.replace("win.png", "door.png")
    );
    assert_eq!(put_rst(PAGE, 1, "50%", "4em"), PAGE.replace("50%", "4em"));
    for indent in ["", "- a\n\n  ", ".. note:: x\n\n     "] {
        let text = format!("{indent}.. image:: a.png\n");
        let pad = " ".repeat(indent.rsplit('\n').next().unwrap().len());
        let text = format!("{text}{pad} :alt: Old\n{pad} :height: 3\n");
        let n = if indent.contains("note") {
            1
        } else {
            usize::from(!indent.is_empty())
        };
        assert_eq!(put_rst(&text, n, "Old", "New"), text.replace("Old", "New"));
    }
    // Another address is another definition, and the author's own stays.
    assert_eq!(
        put_rst(PAGE, 0, "l.png", "m.png"),
        format!(
            ".. omega:images\n\n.. |m| image:: m.png\n   :alt: logo\n\n{}",
            PAGE.replacen("|logo|", "|m|", 1)
        )
    );
    // The next one goes into the same list.
    let once = put_rst(PAGE, 0, "here", "![new](n.png)");
    let twice = put_rst(&once, 2, "End", "End ![last](z.png)");
    assert!(
        twice.starts_with(".. omega:images\n\n.. |last| image:: z.png\n.. |new| image:: n.png\n\n"),
        "{twice}"
    );
    assert_eq!(twice.matches("omega:images").count(), 1);
}

#[test]
fn an_edited_definition_changes_its_images() {
    let mut session = Session::open(Rst, PAGE.to_owned());
    let definition = Kind::Opaque {
        format: "rst",
        kind: "SUBSTITUTION_DEFINITION".to_owned(),
    };
    let logo = nth(&session, &definition, 0);
    let image = nth(&session, &Kind::Image, 0);
    session
        .replace_block(logo, ".. |logo| image:: new.png\n")
        .unwrap();
    assert_eq!(session.flush(), PAGE.replace("l.png", "new.png"));
    let node = session.node(image).expect("the image keeps its ID");
    assert_eq!(session.tree().node(node).attrs["target"], "new.png");
    // Whatever it comes to define: a link around the image, or no image.
    for text in [
        ".. |logo| image:: new.png\n   :target: http://logo\n",
        ".. |logo| replace:: LOGO\n",
        ".. |logo| image:: new.png\n",
    ] {
        session.replace_block(logo, text).unwrap();
        assert!(session.flush().contains(text), "{text}");
        let typed = ".. |logo| image:: x.png\n   :target: http://x\n";
        let mut session = session.clone();
        session.replace_typed(logo, typed).unwrap();
        assert!(session.flush().contains(typed), "{}", session.flush());
    }
    // One in use can't go, be renamed or be defined twice.
    let before = session.flush().to_owned();
    assert!(session.delete(logo).is_err());
    for text in [
        ".. |other| image:: new.png\n",
        ".. |Build| image:: new.png\n",
    ] {
        assert!(session.replace_block(logo, text).is_err(), "{text}");
    }
    let document = row(&session, 0);
    let second = ".. |logo| image:: second.png\n";
    assert!(session.insert_source(document, 0, second).is_err());
    assert_eq!(session.flush(), before);
    // One that nothing uses can.
    let first = nth(&session, &Kind::Paragraph, 0);
    session.replace_block(first, "See |Build|.\n").unwrap();
    session.delete(logo).unwrap();
    assert!(!session.flush().contains("new.png"));
}

#[test]
fn a_reference_becomes_an_image_when_it_is_defined() {
    let mut session = Session::open(Rst, "See |x|.\n".to_owned());
    let document = row(&session, 0);
    session
        .insert_source(document, 1, ".. |x| image:: x.png\n")
        .unwrap();
    assert_eq!(
        images(&Rst, session.flush()),
        ["alt=x target=x.png", "SUBSTITUTION_DEFINITION"]
    );
}

#[test]
fn an_image_alone_is_a_block() {
    let mut session = Session::open(Rst, PAGE.to_owned());
    let id = nth(&session, &Kind::Paragraph, 1);
    assert_eq!(
        session.own_text(id).unwrap(),
        ".. Image::  win.png\n     :WIDTH: 50%\n     :alt: Old window\n"
    );
    session
        .replace_block(id, ".. image:: b.png\n   :alt: B\n")
        .unwrap();
    let written = PAGE.replace(
        ".. Image::  win.png\n     :WIDTH: 50%\n     :alt: Old window\n",
        ".. image:: b.png\n   :alt: B\n",
    );
    assert_eq!(session.flush(), written);
    let (document, end) = (
        row(&session, 0),
        session.tree().node(session.tree().root()).children.len(),
    );
    session.move_block(id, document, end - 1).unwrap();
    assert!(
        session
            .flush()
            .ends_with("http://ci\n\n.. image:: b.png\n   :alt: B\n")
    );
    session.delete(id).unwrap();
    // It can't be cut, or joined to text.
    let mut session = Session::open(Rst, PAGE.to_owned());
    let id = nth(&session, &Kind::Paragraph, 1);
    for at in 0..40 {
        assert!(session.split(id, at).is_err(), "{at}");
    }
    let end = nth(&session, &Kind::Paragraph, 2);
    assert!(session.merge(id, end).is_err());
    assert_eq!(session.flush(), PAGE);
}

/// `text` saved from its view through `via` with `edit` made in it.
fn saved<E: Embed + Clone>(
    reader: E,
    text: &str,
    via: Via<'_>,
    native: &dyn Project,
    edit: impl Fn(&str) -> String,
) -> String {
    let mut session = Session::open(reader, text.to_owned());
    let edited = edit(&session.view(via.writer));
    session.save_view(&edited, via, native).unwrap();
    session.flush().to_owned()
}

#[test]
fn a_saved_rst_view_takes_edits_of_its_list() {
    let via = Via {
        reader: &Rst,
        writer: &RstProjector,
    };
    let edit = |from: &'static str, to: &'static str| {
        saved(md(Flavor::Gfm), MARKDOWN, via, &Gfm, move |view| {
            assert!(view.contains(from), "{view}");
            view.replacen(from, to, 1)
        })
    };
    assert_eq!(
        edit("image:: build.svg", "image:: ci.svg"),
        MARKDOWN.replace("build.svg", "ci.svg")
    );
    assert_eq!(edit("Click", "Press"), MARKDOWN.replace("Click", "Press"));
    assert_eq!(
        edit("title=\"MIT\"", "title=\"X\""),
        MARKDOWN.replace("MIT", "X")
    );
    assert_eq!(
        edit("image:: logo", "image:: icon"),
        MARKDOWN.replace("logo.png", "icon.png")
    );
    // Markup the text no longer agrees with is left out.
    assert_eq!(
        edit(":alt: A nice window", ":alt: A door"),
        MARKDOWN.replace("A *nice* window", "A door")
    );
    // A new image, with an entry in the list.
    let added = saved(md(Flavor::Gfm), MARKDOWN, via, &Gfm, |view| {
        view.replacen(".. |gear|", ".. |new| image:: n.png\n.. |gear|", 1)
            .replacen("Click", "|new| Click", 1)
    });
    assert_eq!(added, MARKDOWN.replace("Click", "![new](n.png) Click"));
}

#[test]
fn a_saved_markdown_view_changes_only_what_was_edited() {
    let via = Via {
        reader: &md(Flavor::Pandoc),
        writer: &Pandoc,
    };
    let edit = |from: &'static str, to: &'static str| {
        saved(Rst, PAGE, via, &RstProjector, move |view| {
            assert!(view.contains(from), "{view}");
            view.replacen(from, to, 1)
        })
    };
    for (from, to) in [
        ("Old", "New"),
        ("here", "there"),
        ("End", "Done"),
        ("win", "door"),
    ] {
        // `win` is in the address and the text; the view has the text first.
        let (from, to) = if from == "win" {
            ("(win", "(door")
        } else {
            (from, to)
        };
        let (was, is) = (from.trim_start_matches('('), to.trim_start_matches('('));
        assert_eq!(edit(from, to), PAGE.replacen(was, is, 1));
    }
}

#[test]
fn a_definition_and_the_text_around_an_image_merge() {
    let defined = PAGE.replace("l.png", "new.png");
    let worded = PAGE.replace("here", "there");
    let merged = merge3(&Rst, PAGE, &defined, &worded).unwrap();
    assert_eq!(merged.text, defined.replace("here", "there"));
    let merged = merge3(&Rst, PAGE, &worded, &defined).unwrap();
    assert_eq!(merged.text, defined.replace("here", "there"));
    // A definition removed on one side and used anew on the other.
    let gone = PAGE
        .replace("See |logo| here\n", "See\n")
        .replace(".. |logo| image:: l.png\n", "");
    let more = PAGE.replace("End.", "End |logo|.");
    assert!(merge3(&Rst, PAGE, &gone, &more).is_err());
    // Two edits of one definition.
    let other = PAGE.replace("l.png", "other.png");
    assert!(merge3(&Rst, PAGE, &defined, &other).is_err());
}

#[test]
fn a_heading_with_an_image_takes_its_links_along() {
    let text = "# Set ![x](x.png) up\n\nSee [a](#set--up).\n";
    let mut session = Session::open(md(Flavor::Gfm), text.to_owned());
    let title = nth(&session, &Kind::Title, 0);
    session.replace_block(title, "Put ![x](x.png) up").unwrap();
    assert_eq!(
        session.flush(),
        "# Put ![x](x.png) up\n\nSee [a](#put--up).\n"
    );
    // And an rST name reaches an image's link.
    let text = "Setup\n=====\n\n.. image:: a.png\n   :target: Setup_\n";
    assert_eq!(images(&Rst, text), ["target=a.png -> Setup"]);
    let mut session = Session::open(Rst, text.to_owned());
    let title = nth(&session, &Kind::Title, 0);
    let _ = session.replace_block(title, "Start");
    let now = images(&Rst, session.flush());
    assert!(now[0].contains("->"), "{}", session.flush());
}

/// Each paragraph of the documents beside an image or holding one, edited alone
/// through each flavor's view: no byte changes outside it but in the list that
/// the text begins with.
fn sweep(paths: Vec<std::path::PathBuf>) -> (usize, usize) {
    let (mut edits, mut refused) = (0, 0);
    let mut others = Vec::new();
    for path in paths {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let tree = Rst.embed(&text);
        let holds = |at: NodeId| {
            let mut stack = vec![at];
            std::iter::from_fn(|| {
                let id = stack.pop()?;
                stack.extend(&tree.node(id).children);
                Some(tree.node(id).kind == Kind::Image)
            })
            .any(|is| is)
        };
        let blocks: Vec<NodeId> = tree
            .preorder()
            .into_iter()
            .filter(|&id| tree.node(id).kind == Kind::Paragraph)
            .collect();
        for (n, &at) in blocks.iter().enumerate() {
            let beside = n.checked_sub(1).map(|n| blocks[n]);
            let near = [beside, Some(at), blocks.get(n + 1).copied()];
            if !near.into_iter().flatten().any(holds) {
                continue;
            }
            let extent = tree.node(at).extent();
            for (name, writer, reader) in formats().into_iter().skip(1) {
                let via = Via {
                    reader: &*reader,
                    writer,
                };
                let mut session = Session::open(Rst, text.clone());
                let id = nth(&session, &Kind::Paragraph, n);
                let Ok(shown) = session.view_blocks(&[id], via) else {
                    continue;
                };
                // A word in the text of the image, or in the paragraph's.
                let content = match tree.sole_image(at) {
                    Some(_) => shown.replacen("![", "![changed ", 1),
                    None => format!("changed {shown}"),
                };
                edits += 1;
                if session.put(id, &content, via, &RstProjector).is_err() {
                    refused += 1;
                    assert_eq!(session.flush(), text);
                    continue;
                }
                let after = session.flush();
                let after = RstProjector.declarations(after).1;
                let before = RstProjector.declarations(&text).1;
                let skipped = text.len() - before.len();
                let head = &before[..extent.start.saturating_sub(skipped)];
                let tail = text[extent.end..].trim_start();
                if !after.starts_with(head) || !after.ends_with(tail) {
                    others.push(format!(
                        "{}: {name}: {:?}",
                        path.display(),
                        &text[extent.clone()]
                    ));
                }
            }
        }
    }
    assert!(
        others.is_empty(),
        "{} of {edits}: {others:#?}",
        others.len()
    );
    println!("{edits} edits, {refused} refused");
    (edits, refused)
}

fn rst_files(directory: &str) -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut stack = vec![root.join(directory)];
    let mut out = Vec::new();
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if path.extension().is_some_and(|e| e == "rst" || e == "txt") {
            out.push(path);
        }
    }
    out
}

#[test]
fn an_edit_beside_an_image_is_all_that_changes_in_the_corpus() {
    let (edits, _) = sweep(rst_files("corpus/rst"));
    assert!(edits > 20, "{edits}");
}

/// The same over docutils' own documents and tests
/// (`scripts/fetch-third-party.sh docutils`, then `cargo test --release -p
/// omega-cli --test images -- --ignored --nocapture`).
#[test]
#[ignore = "takes minutes, and needs docutils fetched"]
fn an_edit_beside_an_image_is_all_that_changes_in_docutils_documents() {
    sweep(rst_files("third_party/docutils"));
}

// Generated documents.

fn words() -> impl Strategy<Value = String> {
    let word = prop::sample::select(vec![
        "a",
        "Pic",
        "the logo",
        "x-1",
        "é",
        "*b*",
        "`c`",
        "[d]",
        "e_",
        "|f|",
        "::",
        "!",
        "<g>",
        "\\",
        "h&amp;",
        "$i$",
        "--",
        "1.",
        "\"j\"",
        "^k",
        ":l:",
        "http://m.org",
    ]);
    prop::collection::vec(word, 1..4).prop_map(|words| words.join(" "))
}

fn image() -> impl Strategy<Value = Spec> {
    let address = prop::sample::select(vec![
        "a.png",
        "b/a.png",
        "a b.png",
        "http://x.org/a?b=1&c=2#d_",
        "a(1).png",
        "\\a.png",
        "é.png",
        "a*b*.png",
        "<a>.png",
        "a\"b.png",
        "a_",
    ]);
    let titles = prop::option::weighted(0.2, words());
    let detail = prop::sample::select(vec![
        ("width", "50%"),
        ("height", "2 em"),
        ("scale", "50"),
        ("class", "a b"),
        ("loading", "lazy"),
        ("attributes", "{width=3 .a}"),
        ("caption", "alt"),
    ]);
    let details = prop::collection::vec(detail, 0..2);
    (
        prop::option::weighted(0.9, words()),
        address,
        titles,
        details,
    )
        .prop_map(|(alt, address, title, details)| {
            let mut out = Spec::new(Kind::Image).attr("target", address);
            if let Some(alt) = alt {
                out = out.attr("alt", alt);
            }
            if let Some(title) = title {
                out = out.attr("title", title);
            }
            for (key, value) in details {
                // The text can't be a caption where there is none.
                if key != "caption" || out.attrs.contains_key("alt") {
                    out = out.attr(key, value);
                }
            }
            out
        })
}

fn shown() -> impl Strategy<Value = Spec> {
    let link = |inner: Spec| {
        Spec::new(Kind::Link)
            .attr("target", "http://l.org/x_")
            .child(inner)
    };
    prop_oneof![
        4 => image(),
        2 => image().prop_map(link),
        1 => image().prop_map(|i| Spec::strong(vec![Spec::text("s "), i])),
        1 => image().prop_map(move |i| Spec::new(Kind::Link)
            .attr("target", "u")
            .children([Spec::text("t "), i])),
    ]
}

fn blocks() -> BoxedStrategy<Spec> {
    let text = |t: &str| Spec::text(t);
    let paragraph = prop_oneof![
        3 => shown().prop_map(|i| Spec::paragraph_of(vec![i])),
        3 => (shown(), shown()).prop_map(move |(a, b)| Spec::paragraph_of(vec![
            text("See "), a, text(", and\n"), b, text(" {x}.")
        ])),
        // Letters right beside it.
        2 => image().prop_map(move |i| Spec::paragraph_of(vec![text("a"), i, text("s{x}")])),
        2 => (shown(), shown()).prop_map(move |(a, b)| Spec::paragraph_of(vec![a, text(" "), b])),
        1 => Just(Spec::paragraph("Plain!")),
        1 => Just(Spec::code_block(None, "code\n")),
    ];
    paragraph
        .prop_recursive(2, 10, 3, |inner| {
            // Without a source to say how a list is spaced, two blocks in an item
            // may run together.
            let one = inner.clone().prop_map(|block| vec![block]);
            prop_oneof![
                prop::collection::vec(inner, 1..3).prop_map(Spec::block_quote),
                prop::collection::vec(one, 1..3).prop_map(Spec::bullet_list),
                (shown(), any::<bool>()).prop_map(|(only, done)| {
                    let item = Spec::new(Kind::ListItem)
                        .attr("task", if done { "done" } else { "open" })
                        .child(Spec::paragraph_of(vec![only]));
                    Spec::new(Kind::BulletList).child(item)
                }),
            ]
        })
        .boxed()
}

fn document(title: &Spec, blocks: &[Spec]) -> Tree {
    Spec::new(Kind::Section { level: 1 })
        .child(Spec::new(Kind::Title).children([Spec::text("T "), title.clone()]))
        // Pandoc joins two lists side by side.
        .children(
            blocks
                .iter()
                .flat_map(|b| [b.clone(), Spec::paragraph("Then.")]),
        )
        .to_tree()
}

/// The same with each image code, so that what a format changes in any document
/// isn't laid to images.
fn coded(spec: &Spec) -> Spec {
    match spec.kind {
        Kind::Image => Spec::inline_code("i"),
        _ => Spec {
            children: spec.children.iter().map(coded).collect(),
            ..spec.clone()
        },
    }
}

fn lost(tree: &Tree, writer: &dyn Project, reader: &dyn Embed) -> Option<String> {
    let text = writer.project(tree, "");
    (means(reader, &text) != tree.semantic("")).then_some(text)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 1500,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_images_keep_their_meaning(
        title in shown(), blocks in prop::collection::vec(blocks(), 1..4)
    ) {
        let tree = document(&title, &blocks);
        let plain: Vec<Spec> = blocks.iter().map(coded).collect();
        for (name, writer, reader) in formats() {
            if let Some(text) = lost(&tree, writer, &*reader)
                && lost(&document(&coded(&title), &plain), writer, &*reader).is_none()
            {
                let (want, got) = (tree.semantic(""), means(&*reader, &text));
                let at = want.iter().zip(&got).position(|(a, b)| a != b);
                let at = at.unwrap_or(want.len().min(got.len()));
                panic!("{name}: {text}\nwanted {:?}\ngot {:?}", want.get(at), got.get(at));
            }
        }
    }
}
