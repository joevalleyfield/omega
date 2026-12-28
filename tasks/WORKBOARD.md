# Ω Workboard

> **Status:** Stage 0 implementation: front ends, semantic tree, sessions, checked writes (also to the file itself), cross-format views and loss codes on view output are built; AsciiDoc files can be viewed as Markdown and rST; definition lists, simple tables, notes and warnings, images, and links by name or to a heading are read and written across formats, and a renamed heading takes its links along; two community styles are built in, `omega style` reports how far a file is from them, a project can choose a style that writes then follow, and `omega format` prints a file in a style
> **Last Sync:** 2026-12-28

## Current Focus (manual triage)

*PM, 2026-12-28, thirty-second scheduled cycle (images).*

**A picture in a Markdown file now shows as a picture in an rST view, and the other way round.** Before, the rST view of `![A pic](a.png)` showed its raw source, and an rST `.. image::` was hidden in a comment in Markdown. Now images that stand alone, images inside a sentence, heading or table cell, and the badges at the top of a README are ordinary images in both formats, with their alt text. You can edit an image or the text beside it through either view, and the rest of the file stays as it was. Plain AsciiDoc images show too; AsciiDoc files are still never changed. Chosen because an image was the one common piece of Markdown that Ω could not read, and it is far more common in the files at hand than `.. code-block::`, last cycle's suggestion.

**How far it reaches:** every image Ω reads in 260 rST files has the address, text and link that docutils gives it. It reads 99 of docutils' 180; most of the others are in figures, tables and other blocks Ω does not read. In 513 Markdown files, 363 of the 395 images read show as pictures in the rST view; the other 32 are inside emphasis or beside text in a link and show as notation. No file's views lost meaning compared with before.

**Choices you might overturn (decided (cycle)), README "Images":** images inside a sentence are defined in a list at the very top of the rST file, above its title; a size goes into a comment in Markdown, so the picture shows there at full size; and the block view's preview shows an image's text and never fetches the picture.

**Decided (user, 2026-12-28):** a badge uses rST's own image form, so that it shows as a picture. This replaces the `omega-nest` role chosen for badges on 2026-12-07.

**Cost:** deleting an rST definition that an image uses is now refused. Two people who each add an image inside a sentence of an rST file get a merge conflict in the list at its top. **Left:** figures with a caption of their own, images with a `:name:`, and AsciiDoc images with attributes stay as source or in a comment. The AsciiDoc reading was not compared with Asciidoctor, which is not installed here, and git's documentation has no images to try it on.

**Next in line (an idea of mine):** `.. code-block::` in rST, because the code is still hidden in a Markdown view and `.. code::` already works, so it should be a small step. After that, figures with captions.

Task `261228-images-as-structure`, closed. Parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-27, thirty-first scheduled cycle (notes and warnings).*

**A warning in one format now shows as a warning in the others, and you can edit the text in it.** Before, a `.. warning::` in an rST file was hidden in a comment when viewed as Markdown, so a reader never learned that it was there. The text of a GitHub alert (`> [!WARNING]`) vanished from a rendered rST view in the same way. Now notes, tips, warnings and the like are read in rST, in every kind of Markdown and in AsciiDoc, and each view writes its own usual form. AsciiDoc files are still never changed. Chosen because these blocks hold the sentences a reader most needs, and because the one-pager lists rST directives as a hard problem: this is the first kind with text in it that Ω understands.

**How far it reaches:** Ω reads 143 of the 147 that docutils finds in 295 rST files; the other four are inside footnotes and field lists. It reads all 97 it used to show as source in git's documentation. When you change a word in one through a view, only that paragraph changes in the file. The first version also rewrote the opening line; that was corrected in the same cycle.

**Choices you might overturn (decided (cycle)), README "Admonitions":** GitHub has five kinds and rST nine, so "danger" and "error" become a caution alert, "attention" a warning and "hint" a tip, with the exact name in bold. Plain Markdown gets a quote that begins with **Warning**. A Pandoc block written by hand as `::: note` counts as a note, as it does for `pandoc`.

**Cost:** six test and documentation files no longer keep their full meaning through a view, because text that used to be hidden is now read. Five hold a dividing line inside a note, which rST can't have, and one has emphasis that plain Markdown can't close. Each is reported when it happens. **Left:** a note with a `:name:` or a class of its own stays hidden in a comment, and `> [!note]` in small letters is read as a quote, though GitHub shows an alert.

**Next in line (an idea of mine):** `.. code-block::` in rST, because a Markdown view still hides that code in a comment, while the same block written `.. code::` shows. After that, unnamed rST links (`261226-names-that-lead-into-the-document`).

Task `261227-admonitions-as-structure`, closed. Parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-27, thirtieth scheduled cycle (Markdown links to headings).*

**Rename a heading in a Markdown file, and the links to it follow in the same write.** Before, `[setup](#getting-started)` kept the old address after the heading became "Install", and nobody was told. Now it says `#install`. This works with `omega replace`, in the block view, and when you save an edited view. Chosen because agents rename headings in long Markdown files all the time, and this README alone has 165 such links. It extends to Markdown what you decided for rST the same day.

**How far it reaches:** Ω looks at where each link leads, not at its words. So two headings with the same title are told apart, also when a write changes their numbering. It was tried with about 2,000 renames in 198 real files, and `pandoc` read the results. The links that did not end up on the renamed heading were of two kinds: links to an HTML tag beside the heading, which still work, and Pandoc's `[Heading text]` links, which break but are counted in a note.

**Choices you might overturn (decided (cycle)), README "Addresses of headings in Markdown":** deleting a heading that links still lead to is now refused, where before it went through and broke them; so a section listed in a table of contents cannot be deleted until its entry is gone. Every checked write follows links, so adding or moving a section can also change an address elsewhere in the file. A merge that would lead a link to the wrong heading is a conflict.

**Left:** links from other files are not changed, and the write does not mention them. HTML links are counted but not changed. In a file with Windows line endings, a link broken across lines right before its address is missed without a note; this is a parser bug (`261126-lossy-markdown-parses`). GitHub's address rule was not checked on github.com. **Next in line (an idea of mine):** rST links without a name (`` `text`__ ``), because they are the largest group still dead in a Markdown view (`261226-names-that-lead-into-the-document`).

Task `261227-markdown-heading-links-follow-rename`, closed. Parser fork did not move; nothing pushed. Maintenance count: 1.

*2026-12-27, asked for by the user (links to headings, and renaming a heading).*

**Rename a heading and the links that use its words follow, in the same write.** It works with `omega replace`, in the block view, and when you change only the heading in a Markdown view of an rST file. A link that said the old words says the new ones; a link with its own text keeps it. In 188 trial renames over real rST files, docutils found all 405 links still leading to the renamed section.

**Links to headings now work in a Markdown view of an rST file.** Before, `` `Getting started`_ `` was a dead link that showed raw source. Now it is `[Getting started]`, and the view ends with a short list, under `<!-- omega:headings -->`, that says where such links lead. That gives 1,029 more working links over 260 rST files. No file's views lost meaning.

**Choices you might overturn (decided (cycle)), README "Links to a heading":** a rename is refused when links use the heading and the new words already name something else, since the links would lead to the wrong place; deleting a heading that links use is refused too, where before it went through and broke them; and Markdown files are not touched, so `[text](#heading)` there does not follow a rename. **Left:** where Ω cannot read part of a file, such as an unknown directive, the write says how many places to check. If one person renames a heading while another edits a paragraph that links to it, the merge is a conflict.

**Next in line (an idea of mine):** the same rename for Markdown's own `[text](#heading)` links, because agents write many of them and a rename still breaks them silently. Task `261226-names-that-lead-into-the-document`, still open for unnamed links and marked spots. Parser fork did not move; nothing pushed. Maintenance count: unchanged.

*PM, 2026-12-27, twenty-ninth scheduled cycle (parser fork maintenance).*

**Nothing changes for an operator. Ω's Markdown parser is up to date with the original project again.** Ω builds on its own copy of the Panache parser with six fixes added. Upstream made four small changes since last time, none to the parser itself, so the fixes moved over unchanged. All six are still needed: without them, Ω's tests or the parser's own fail. Every check passes with the new version. Chosen because this upkeep was due and goes ahead of other work.

**Found on the way:** two block view tests can wait forever instead of failing, and this cycle's first test run got stuck there. It passed when started another way. Two older test runs, about 14 and 4 hours old, were still stuck at the same place and were left alone, because this cycle did not start them. New task `261227-server-end-tests-hang`.

**Next in line (an idea of mine, unchanged):** links to headings in rST files, because they are the largest group of links still dead in a Markdown view (`261226-names-that-lead-into-the-document`). **Decided (user, 2026-12-27):** when a heading is renamed, Ω also updates the links that use its words, in the same write. Not built yet.

Task `261013-panache-local-fixes`, run record `tasks/recurring/runs/261227-panache-fork-maintenance.md`. Pushed to the parser fork: `omega` and `pin/c11a856b` at `c11a856b`, `main` at `3617dd9d`. Maintenance count: 0.

*PM, 2026-12-26, twenty-eighth scheduled cycle (links by name).*

**A link by name now works in the other format's view.** In rST you write `` `the guide`_ `` and give its address once, further down; Markdown has `[the guide]` for the same thing. Before, the other view showed a dead link with raw source as its text, and hid the address in a comment. Now both the link and its address line are ordinary Markdown or rST. Change the address once, in either format, and every link that uses it follows. Chosen because this was by far the most common thing Ω could not read in real rST: docutils' 60 documentation files hold about 3,400 unread links, against 29 notes and 3 code blocks. That is why it went ahead of last cycle's suggestion, code blocks and notes.

**How far it reaches:** over 260 rST files, about half of the unread links (1,981 of 4,040) now work, and every one leads where docutils says it should. The rest still show as dead links. Most of those lead to a heading in the same document. In docutils' `config.rst`, for example, 111 links to headings are still dead. No file's views lost meaning compared with before.

**Choices you might overturn (decided (cycle)), README "Named links":** deleting or renaming an address line that links still use is refused, where before an rST file let it through and the links broke; a link's title goes in a comment in rST, which has no place for it; and a name that is undefined or claimed twice is left as source. **Left:** links to headings, unnamed links and links to a marked spot in the text (new task `261226-names-that-lead-into-the-document`). A link whose text is code or emphasis still doesn't look like a link in rST.

**Next in line:** parser fork maintenance, which is due. After that (an idea of mine): links to headings, because they are the largest group still dead. **One question for you comes with it:** when a heading is renamed, should Ω also update the links that use its words? Today the rename goes through and those rST links break unseen. Recommended: update them in the same write, since refusing would make an ordinary edit fail. Task `261226-named-links-as-structure`, closed. Parser fork did not move; nothing pushed. Maintenance count: 4, so the next cycle is fork maintenance.

*PM, 2026-12-26, twenty-seventh scheduled cycle (tables).*

**A Markdown table now shows as a table in an rST view, and a simple rST table shows as a table in a Markdown view.** Before, the other format's view hid every table in a comment, so a reader never saw it. You can also list and read single cells, change one with `omega replace` or in the block view, and merge edits that two people made to different rows. Chosen because a table was the most common block Ω could not read in this repository's own Markdown, and agents write many of them. This was picked over AsciiDoc attribute lines, last cycle's suggestion, since those help only a format that can be viewed but not edited.

**How far it reaches:** as GitHub Markdown, 94 of the 96 tables in this repository are read, and as Pandoc Markdown all 96. Of 78 rST tables in the reference documents only 14 are; the rest have merged cells, no header row, or lists and several paragraphs in a cell, and still go into a comment. No file's views lost meaning compared with before.

**Choices you might overturn (decided (cycle)), README "Tables":** plain CommonMark has no tables, so it gets a GitHub table with a comment `<!-- omega:table -->` above it; column alignment in rST is a comment, because rST has no place for it; and long cells are not wrapped, so an rST table can have very long lines. **Left:** in an rST file, a cell cannot take text wider than its column (replace the table, or edit it through a Markdown view), and rows and columns cannot be added one at a time (`261011-omega-requirements`, Open Fronts). **Next in line (an idea of mine):** rST code blocks and notes (`.. code-block::`, `.. note::`), because a Markdown view still hides them in comments and they are ordinary content in rST documents. Task `261226-tables-as-structure`, closed. Parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-26, twenty-sixth scheduled cycle (definition lists in every format).*

**Lists of terms and their explanations, such as a manual page's options, now show as readable lists in every view.** Before, an rST or Pandoc definition list was hidden in a comment when viewed in the other format, and an AsciiDoc one appeared as raw source. Now Ω reads the terms and their text, so you can edit a paragraph inside a definition, and two people's edits to different entries merge instead of conflicting. Chosen because these lists were the largest part of AsciiDoc still shown as source, and because the one-pager asks whether Ω can take a new kind of content that some formats lack. It can: this is the first one added since the original set.

**Choices you might overturn (decided (cycle)), README "Definition lists":** plain Markdown and GitHub Markdown have no such list, so they get an ordinary bullet list with a comment `<!-- omega:definitions -->` above it; in rST, terms that share one explanation become separate entries, and the first shows as empty in a browser. **Cost:** three of 243 rST test files no longer survive a trip through GitHub or Pandoc Markdown, because the list no longer hides an equation, a numbered list or a comment that already failed inside ordinary lists. **Left:** 32 of the 475 description lists in git's documentation are still shown as source, nearly all because an `ifdef` line stands between entries; that waits on how such lines are modelled inside a block (`261218-asciidoc-third-format`). Terms can't be edited alone from the command line yet. **Next in line (an idea of mine):** AsciiDoc paragraphs and listings with an attribute line or title, because every manual page's synopsis is one. Task `261226-definition-lists`, closed. Parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-25, twenty-fifth scheduled cycle (AsciiDoc: finished work recovered, and the first view).*

**You can now read an AsciiDoc file as Markdown or rST: `omega view --as md FILE.adoc`, or `--as rst`.** Headings, text, plain lists, code and links come out as normal Markdown or rST. What Ω does not understand yet, such as description lists and tables, is shown as its AsciiDoc source in a labelled block, so nothing is hidden. Over git's documentation every Markdown view keeps the meaning Ω reads, and all rST views but one, which is reported. The `.adoc` file is never changed, and editing commands still refuse it. Chosen because the third format is the first real test of whether Ω works beyond Markdown and rST, and until now an operator could only inspect such a file.

**Recovered on the way:** reading bold, italic, code and links in AsciiDoc was finished on 2026-12-21 but never reached `main`. That cycle worked in a scratch workspace, its commits stayed on a side line, and later work started without them. They are landed now. No other side line holds missing work. **An idea of mine:** a cycle that uses a scratch workspace should not end until its commits are on the main line or its report says they are not, because nothing else would notice.

**Choices you might overturn (decided (cycle)), README "AsciiDoc in a view":** blocks Ω cannot read are shown as source instead of hidden in comments; an AsciiDoc block between two sections now belongs to the section before it; and Markdown and rST views changed slightly, so carried text that spans lines is readable instead of encoded. **Left:** a manual page's options are description lists, so they still look like AsciiDoc source. The block view's browser test could not run in this sandbox. **Next in line (an idea of mine):** description lists, because they are the largest part still shown as source and rST has them natively. Tasks `261221-adoc-inline-structure` and `261225-view-asciidoc`, both closed. Parser fork did not move; nothing pushed. Maintenance count: 1.

*2026-12-25, asked for by the user (unusual spaces in rST).*

**An rST line that holds only an invisible character, such as a no-break or thin space, is now read as blank, as docutils reads it.** Before, Ω read it as text and misread what followed without a word: a directive after it became plain text and a code block. The same was true of such a character after `::`, `..`, an underline or a bullet, and that is fixed too. Such characters often arrive by copying from a web page. One of docutils' own documents, `mathematics.rst`, now reads right in full. Files keep their bytes. **Left:** docutils also ends a line at a few rare characters such as U+2028, and Ω doesn't (README, "Unusual spaces in rST"; task `261224-rst-unicode-blank-lines`, closed). Nothing pushed. Maintenance count: unchanged.

*2026-12-25, asked for by the user (headings that move).*

**When an edit in an rST view moves other headings to another level, Ω now says which.** Taking the title out of such a view moves up every heading under it, because rST numbers levels by the order underlines first appear. The save still writes what the edited view says; one line now names the headings that moved without being edited, in `save-view`, `save-view --base` and `merge3`. A level changed on purpose isn't named (task `261214-save-whole-edited-view`, README rule 4). Nothing pushed. The next step named by the twenty-fourth cycle, below, still stands. Maintenance count: unchanged.

*PM, 2026-12-25, twenty-fourth scheduled cycle (parser fork maintenance).*

**The Markdown parser Ω builds on is current with upstream again, and nothing changes for an operator.** Upstream had two new commits, both updates to its editor extension's and web workers' packages, with none to the parser. Our six fixes are all still needed: without them, table rows without a pipe, indented `#` lines and some bare links are misread. They moved over unchanged. Chosen because maintenance was due and comes before other work. The updated fork is on the public GitHub copy, and Ω builds from it. **Next in line (an idea of mine):** rST lines that hold only an unusual space character (`261224-rst-unicode-blank-lines`), because Ω misreads the text after them with no warning, and one of docutils' own documents has such a line. Nothing waits on a decision. Maintenance count: 0. Record: `tasks/recurring/runs/261225-panache-fork-maintenance.md`.

*PM, 2026-12-25, twenty-third scheduled cycle (block view: text an agent appends).*

**When an agent adds text to the end of a file you are editing in the block view, Ω now checks that it fits your unsaved edits.** Usually it does, and it arrives as before with no question, also while it is still streaming in. Where it would read wrongly, the page shows a conflict and changes nothing. Before, it was put in regardless: an item added to a list whose bullets you had changed became a second list, and text arriving after an unclosed code fence disappeared into the code. Chosen because appending is how agents usually write to an open file, and this was the one way in that nothing checked (task `261224-append-skips-merge-check`, closed). **Choices you might overturn (decided (cycle)), README "Text that only arrives":** blocks you added at the end stay above what arrives; a block you edited may keep growing at its end without a question if the two changes touch different words; and an older undo step that can't take the new text is dropped without a message (before, one such step cleared the whole undo history). `omega merge3` changed in two small ways too: it merges a list replaced by a paragraph beside a new item, and where both sides changed the blank lines at one place it keeps the larger gap. **Left:** on a very large file (300 KB) with 30 undo steps, taking in new text needs about 0.8 seconds. **Next in line:** parser fork maintenance, which is due. After that (an idea of mine): the rST lines that hold only an unusual space character (`261224-rst-unicode-blank-lines`), because they garble what follows with no warning. Parser fork did not move; nothing pushed. Maintenance count: 4, so the next cycle is fork maintenance.

*PM, 2026-12-24, twenty-second scheduled cycle (block view: settling conflicts).*

**When you and an agent change the same block, the block view now shows both versions and lets you choose.** For each such place you pick yours, the file's or, where it makes sense, both. Your other edits and the file's other changes are kept. Before, the page only offered the file's version, which dropped all your unsaved edits. The result stays in the page until you save. Undo brings back your text and the conflict. Chosen because a document edited by a person and an agent together is what Ω is for, and this was the place where one still had to give way unseen (task `261224-settle-conflicts-in-block-view`, closed). **Choices you might overturn (decided (cycle)), README "Settling a conflict":** "both" always puts yours first; where you and the file changed different lines of one block, the joined text is picked to start with. The three-way merge task is closed too, with headings through views and the pinned parser forks. **Left:** text that another program appends to the file joins your edits without the check a merge gets, so a list can split in two with no warning (new task `261224-append-skips-merge-check`). **Next in line (an idea of mine):** fix that, because appending is how agents usually write to a file you have open. Parser fork did not move; nothing pushed. Maintenance count: 3.

*2026-12-24, asked for by the user (three-way merge).*

**Two people, or you and an agent, can now change one document at the same time and keep both changes.** `omega merge3 BASE OURS THEIRS` merges block by block, across Markdown and rST; `omega save-view --base` saves a view over a file that changed since, which used to undo the other change without a word; `omega merge-driver` does it inside `git merge`; and the block view merges an outside change to another block by itself. On 835 pairs of real edits from this repository, git and Ω agreed byte for byte wherever both merged (354), and Ω merged 66 that git could not. **Two choices you might overturn (decided (cycle)):** two different additions at one place conflict, and a paragraph changed by both sides on different lines merges but is reported. **Headings too:** a heading retitled, added, removed or moved a level in the other format's view is now saved and merged, where before it refused the whole save. rST still refuses a level that skips one, since it can't hold it (task `261224-headings-through-views`). **Left:** a moved block the other side edited still conflicts (task `261224-three-way-merge`, closed).

*PM, 2026-12-24, twenty-first scheduled cycle (views: list spacing and link names).*

**Converting between Markdown and rST no longer changes list spacing or breaks named rST links.** A tight or loose list stays that way there and back. Before, tight lists holding a nested list or code block often came back loose, with no warning. A named link that something else refers to now keeps its name, including after `put` or `save-view`; before, such a write could break the reference in the rST file itself. Chosen because it was a silent change on real documents. **Two choices you might overturn (decided (cycle)):** an rST list written with blank lines now shows as loose in Markdown, so GitHub spaces it more widely than the rST page; and `put` now takes the list spacing of the content you give it instead of keeping the old one (README, list spacing; task `261224-views-drop-list-spacing-and-link-names`, closed). Where rST cannot say which spacing a list has, the view adds a `.. omega:tight` or `.. omega:loose` comment. **Left:** Pandoc heading attributes are still dropped without a word (`261223`); a line holding only an unusual space character is read as text in rST, which garbles what follows (new task `261224-rst-unicode-blank-lines`). **Next in line (an idea of mine):** fix that space-character misreading, then heading attributes. Parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-24, twentieth scheduled cycle (styles: print a document in a style).*

**You can now print a Markdown or rST file in a house style: `omega format [--style NAME] FILE`.** It uses the style your project chose, or the one you name. It changes no file. It says how many places it rewrote, and prints nothing if the result would read differently. Chosen because this is the "canonical view" the one-pager promises, and the first time a style produces something usable from a whole document. Nearly all of the repository and corpus prints (one rST file with a tab is refused). **Left:** writing the file in place waits on explicit release (README Q4, deferred); Pandoc-only syntax is not checked; rST with tabs or a math directive is refused (task `261224-print-in-style`, closed). The choices are **decided (cycle)**, README "Printing a document in a style". Two you might overturn: the draft rST style turns `a)` and `(i)` list numbers into `a.` and `i.`, and a file with no chosen style is refused instead of guessed. **Found along the way, not checked:** converting between formats may tighten a loose list or rename an rST `__` link, as `format` would have without a fix. **Next in line (an idea of mine):** check that, since it would be a silent change in views. Parser fork did not move; nothing pushed. Maintenance count: 1.

*PM, 2026-12-23, nineteenth scheduled cycle (parser fork maintenance).*

**The Markdown parser Ω uses is up to date with upstream again, and nothing changes for an operator.** Upstream only bumped dependencies, so Ω reads documents as before. Our six fixes are still needed and carried unchanged. All checks pass against the new pin, and the fork's branches are pushed (task `261013-panache-local-fixes`; run record `tasks/recurring/runs/261223-panache-fork-maintenance.md`). The fork's GitHub checks have still not run since 2026-12-10; cause unknown. **Next in line (an idea of mine):** have writes through the other format's view apply the rest of a chosen style, such as emphasis and code fences (`261015-operation-spelling-style`), since styles now affect writes and this is where they visibly stop. Maintenance count: 0.

*PM, 2026-12-23, eighteenth scheduled cycle (styles: writes follow a project's choice).*

**A project can now say which style its files take, and Ω's writes follow it.** List the file patterns and style names in `.omega/config.toml`. New lists, headings and rST underlines then use that style, and `omega style FILE` says which style was chosen. Where the style's spelling would change the meaning, the write copies the document instead and says so. Without that file, writes behave as before. Chosen because it is the first time a style does anything for a writer. **Left:** content written through the other format's view takes only the style's list markers; emphasis, code fences and a few other spellings are not applied yet (task `261015-operation-spelling-style`). The file name, patterns and fallback rules are **decided (cycle)**, README "Choosing a style for a project's files", for you to overturn. Parser fork did not move; nothing pushed. Maintenance count: 4, so the next cycle is fork maintenance.

*PM, 2026-12-23, seventeenth scheduled cycle (Markdown text that views dropped).*

**Viewing Markdown as rST no longer silently drops the three kinds of text found last cycle.** The rest of a code fence line, `{…}` after a link, and a space or tab written as `&#32;` or `&#9;` now cross into rST and come back. In CommonMark and GFM, `{…}` after a link is now read as ordinary text, which is how those formats show it. Chosen because Ω promises to name every loss, real files hit this, and it was the main reason `omega residual` refused files: over the repository, refusals fell from 53 to 19. The choices are **decided (cycle)**, README "Text that has to be in the meaning", including the retirement of the loss code `rst/code-language-dropped`, since those languages are now carried (task `261222-md-text-missing-from-meaning`, closed). **Still dropped without a word:** Pandoc heading attributes (`# T {#id}`) and rST's escaped space at the edge of a paragraph (task `261223-attributes-and-escapes-still-unread`). **Next in line (an idea of mine):** let a project say which style a file takes and have writes follow it (`261129-stage-1-styles`), since that is the largest step left before styles do anything for a writer; heading attributes are a smaller alternative. Parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-22, sixteenth scheduled cycle (styles: files Ω could not measure).*

**`omega style` and `omega residual` now answer most of the documents they used to refuse.** Over the repository, the harvested samples and the third-party sources, refusals fell from 186 of about 3,300 files to 53, and no file was given back with different bytes. Chosen because you settled that styles are where Ω is going, and a style should be measurable on the files you have. It also showed that a style plus exceptions holds real layout without keeping spans of the original text. The 53 left are listed by cause in task `261129-stage-1-styles` (mainly text Ω's meaning does not hold, the rST math directive, and tabs); the choice to leave them is **decided (cycle)** (task `261222-residual-refused-shapes`, closed). **Found along the way, not fixed:** viewing a Markdown file as rST silently drops some text, such as `{width=1}` after a link, or anything after the language on a code fence line. The source file is unharmed, but Ω promises to name every loss (task `261222-md-text-missing-from-meaning`). **Next in line (an idea of mine):** fix that next, since it breaks a stated invariant and accounts for 35 of the 53 refusals. Parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-22, fifteenth scheduled cycle (styles: which style is this file in).*

**You can now ask Ω how far a file is from a style: `omega style FILE`.** It names the closest style for a Markdown (read as CommonMark) or rST file, counts what Ω would have to remember to give the file back exactly, and lists by line where the file differs. It changes nothing. Your two accepted community styles are built in, and you can add your own in a project or user folder. Chosen because you settled that styles are where Ω is going, and this is the first time they say something about a real document. What is left: with only the built-in styles there is one candidate per format, so the useful part is the line list; no write follows a style; and about 6% of 3,100 real files cannot be measured yet, mostly shapes the measuring code does not match. The names, folders and ranking rules are **decided (cycle)**, README "Inferring a document's style" (task `261129-stage-1-styles`, slice 6, still open). **Next in line (an idea of mine):** measure more of those files before writes follow a style, since writes that depend on a style should cover the files you have; then the blocks that `show` prints and `replace` refuses (`261221-replace-refuses-own-text`). Parser fork did not move; nothing pushed. Maintenance count: 1.

*PM, 2026-12-22, fourteenth scheduled cycle (parser fork maintenance).*

**The Markdown parser Ω uses is up to date with upstream again, and nothing changes for an operator.** Upstream made one release and a few dependency bumps without touching parser code, so Ω reads documents as before. Our six fixes are still needed and carried unchanged. All checks pass against the new pin, and the fork's branches are pushed (task `261013-panache-local-fixes`; run record `tasks/recurring/runs/261222-panache-fork-maintenance.md`). The fork's GitHub checks have not run since 2026-12-10, nightly ones included; cause unknown. **Settled after the cycle (you):** styles are where we are going and the original source is not thrown away, so styles no longer wait on a storing decision. **Next in line (proposed):** style inference (`261129-stage-1-styles`, slice 6); then the blocks that `show` prints and `replace` refuses (`261221-replace-refuses-own-text`). Maintenance count: 0.

*PM, 2026-12-21, thirteenth scheduled cycle (agents: reading one block).*

**An agent can now read one block of a file in full: `omega show FILE ROW`.** Before, the row listing cut text at 72 characters, so an agent had to slice the file by byte ranges before it could use `omega replace`. `show` works on any row, from a paragraph to a whole section. Listing commands piped into `head` no longer crash. Chosen because reading, editing and replacing a block is the basic loop for an agent working on documents, and the styles work still waits on your answer. What is left: `replace` refuses a few blocks that `show` prints, mostly rST literal blocks written after `::` (task `261221-replace-refuses-own-text`); that is the next proposed step. The choices are **decided (cycle)**, README "Reading a block" (task `261221-cli-read-one-block`, closed).

**Publishing check (your note of 2026-12-20):** the GitHub repository `joevalleyfield/omega` is public, MIT licensed, with `main` as its branch. Nothing is on crates.io (`publish = false`), there is no docs site, and the repository has no topics or homepage. Its description names Markdown and rST but not AsciiDoc. It can be referenced publicly. Both parser forks are public and pinned by commit, so the sibling checkouts and the fork go-ahead in the entry below are settled.

**Still waiting on you:** whether to store a style selector plus exceptions yet. Parser fork did not move; nothing pushed. Maintenance count: 4, so the next cycle is fork maintenance.

*PM, 2026-12-20, after the twelfth cycle (your answer: where the AsciiDoc fork lives).*

**Old man-page-style AsciiDoc now reads as sections: `omega sem` leaves none of git's 852 documentation files unread (800 before).** On your answer (a public fork with a path dependency), Ω builds its AsciiDoc parser from a sibling checkout, `../asciidoc-parser-omega`, whose `omega` branch is upstream's 0.32.0 release plus the two-line heading rule, now with tests. Ω finds 3,988 section titles there, against Asciidoctor's 3,987; printing back is still exact. Anyone building Ω now needs that checkout beside the repository, as for Panache (`AGENTS.md`). **Waiting on you:** the go-ahead to create the public fork on GitHub and push `omega` to it; until then the branch is local only. **An idea of mine:** let the Panache maintenance cycle also sync this fork, since it is kept the same way (task `261220-asciidoc-parser-fork`, closed).

*PM, 2026-12-20, twelfth scheduled cycle (third format: AsciiDoc meaning).*

**`omega sem FILE.adoc` now shows an AsciiDoc file's meaning in Ω's shared tree, the same tree Markdown and rST files have.** Sections, titles, paragraphs, bullet and numbered lists (with checkboxes), code blocks, quotes and breaks map to the kinds the other formats use, with no new kind. Everything Ω cannot yet read faithfully (description lists, tables, admonitions, inline markup, blocks with attribute lines) stays one opaque node that keeps its text exactly, rather than a guess. Chosen because styles and the AsciiDoc parser fork both wait on your answers, and this was the next AsciiDoc step that waits on neither. The catch: the parser misreads old man-page-style two-line headings, so from the first such heading to the end of the file Ω reports one opaque node and says why on standard error. That covers most of 800 of git's 852 documentation files, so the parser fork is now what limits AsciiDoc. Other commands still refuse `.adoc`; printing back is still exact. The engineer's choices (levels, attribute lines, when a verbatim block counts as code) are **decided (cycle)**, README "AsciiDoc (proposed)", "The semantic tree, stage 0" (task `261220-omega-adoc-sem`, closed). **Still waiting on you:** (1) where the AsciiDoc parser fork lives (**an idea of mine:** a public fork with a path dependency, as Panache is kept; it now unblocks `sem` on man pages); (2) whether to store a style selector plus exceptions yet. **Next in line (proposed):** AsciiDoc inline structure, or the fork once you choose its home. An intake note arrived mid-cycle (`tasks/in/261220-check-publishing-visibility.md`); it is left uncommitted for triage. The block-view page test did not run (Chrome would not start in the sandbox); everything else in `scripts/check.sh` passed. Parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-20, eleventh scheduled cycle (Markdown meaning: wrapped inline code).*

**Inline code that wraps over two lines now means what every CommonMark reader shows: the line break counts as a space.** Before, Ω kept the line break inside the code, so its meaning differed from the rendered page, the rST view split the code across lines, and rewrapping a paragraph would have counted as a change of meaning, which the styles work cannot allow. The project's own files had 33 such spans, 4 of them in the README; none is misread now, and every file still prints back byte for byte. An rST literal that really holds a line break now crosses into Markdown in the generic carrier instead of losing it (**decided (cycle)**, README "The residual" and the carriers list). Chosen over AsciiDoc semantics because this was wrong meaning on real documents today, and AsciiDoc still waits on where its parser fork lives (task `261217-code-span-line-break`, closed). **Still waiting on you:** (1) where the AsciiDoc parser fork lives (**an idea of mine:** a public fork with a path dependency, as Panache is kept); (2) whether to store a style selector plus exceptions yet. **An idea of the engineer's:** let the rST reader also count a literal's line breaks as spaces, as docutils renders them, so such literals cross into Markdown as plain code. **Next in line (proposed):** AsciiDoc stage-0 semantics (`omega sem` for `.adoc`). The block-view page test did not run (Chrome would not start in the sandbox); everything else in `scripts/check.sh` passed. Parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-20, tenth scheduled cycle (third format: AsciiDoc stage 0).*

**Ω can now read AsciiDoc files: `omega roundtrip adoc` and `omega tree FILE.adoc` work, and every file prints back exactly.** All 852 AsciiDoc files of git's documentation come back byte for byte, also with Windows line endings, a byte-order mark or no final newline. Include and conditional lines are kept as opaque nodes. Other commands refuse `.adoc` files with a clear message; before, some of them sent such a file to the Markdown reader. Chosen because styles still wait on your answer, and the third format was the other live front. The catch: two-line (man-page-style) headings are misread until the parser fork exists, so on git's man pages the tree shows wrong blocks, though no byte is lost (tasks `261220-omega-adoc-stage-0` and `261218-choose-asciidoc-parser`, both closed). **Waiting on you:** (1) where the AsciiDoc parser fork lives; **an idea of mine:** a public fork with a path dependency, as Panache is kept, because a vendored copy would be about 296k lines burying one patch (`261218-asciidoc-third-format`, "Open Fronts"). (2) Whether to store a style selector plus exceptions yet (from the seventh cycle). **Next in line (proposed):** AsciiDoc stage-0 semantics (`omega sem` for `.adoc`), or the fork once you choose its home. Parser fork did not move; nothing pushed. Maintenance count: 1.

*PM, 2026-12-19, ninth scheduled cycle (parser fork maintenance).*

**The Markdown parser Ω uses is up to date with upstream again, and nothing changed for an operator.** Upstream added three commits (a language-server fix and two dependency bumps), none in the parser, so Ω reads documents as before. Our six fixes are all still needed and carried unchanged, and `scripts/check.sh` passed against the result. Both fork branches are pushed (task `261013-panache-local-fixes`; run record `tasks/recurring/runs/261219-panache-fork-maintenance.md`). The fork's GitHub checks again did not start for the new `main`, as in the last two maintenance cycles. **Still waiting on you:** whether to store a style selector plus exceptions yet (from the seventh and eighth cycles). **Next in line (proposed):** the AsciiDoc oracle check against Asciidoctor (`261218-choose-asciidoc-parser`), unless your answer on storing opens the styles work first. Maintenance count: 0.

*PM, 2026-12-19, eighth scheduled cycle (third format: choosing the AsciiDoc parser).*

**Ω will read AsciiDoc with an existing Rust parser, unmodified, and not a fork or one we write.** Run over all 852 AsciiDoc files of git's documentation, the parser's blocks tile each file exactly once the conditional and include lines are set aside by a small pass of our own, which puts them back byte for byte in every file. Its inline spans are wrong for indented paragraphs (about 15% of inline nodes), so Ω keeps those paragraphs as plain block text and loses nothing. The other candidate, a tree-sitter grammar, had errors in 808 of 852 files. Task `261218-choose-asciidoc-parser` stays open for the oracle check against Asciidoctor, CRLF and BOM files, and other corpora. No command changed for an operator. **Waiting on you:** whether to store a style selector plus exceptions yet (the styles work cannot go further without it). Parser fork did not move; nothing pushed. Maintenance count: 4, so the next cycle is fork maintenance.

*PM, 2026-12-19, seventh scheduled cycle (styles: the writer as a release).*

**A document can now let go of its style exceptions and still mean the same thing.** The writer adds the escapes a text needs (Markdown `\*`, rST `\ ` and similar) and the layouts it needs, so writing with only the free exceptions reads back as the same document, for Markdown and rST, over the whole test set and over generated text. Nothing is stored and no command changed. Rare failures remain in long generated runs (one in ten Markdown runs, three in eight rST runs); they are listed in the README under "The writer as a release". Task `261219-residual-writer-release`, closed. The page test did not run: Chrome would not start in the sandbox. **Next in line (proposed):** the first stored form (a selector plus exceptions held in place of the source), or slice 6, inference; either needs your word on whether to store anything yet. Parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-18, sixth scheduled cycle (styles: who owns an exception).*

**Settled how a stored style exception will name its node, and what a write may change.** Nothing is stored yet and no command changed. A new test runs 16 kinds of write over the rST files and finds no exception changed outside the stated reach. It found two gaps (a list item's marker spacing, and an empty `..` comment), now in the README under "The residual". Both parsers now carry a named, pinned set of writing rules, so a style can later say which rules it assumed. Task `261218-residual-entry-owners`, closed. The page test did not run: Chrome would not start in the sandbox (as in earlier cycles). **Next in line (proposed):** slice 5d, a writer that keeps the meaning when it uses only the free exceptions; known cases are Markdown `\*` and rST `\ `. Parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-18, fifth scheduled cycle (styles: the residual for rST).*

**`omega residual STYLE.toml FILE.rst` now shows where an rST file departs from the `community-rst` style**, as it already did for Markdown. For 17 of 18 rST files in the test set, Ω can rebuild the file exactly from its meaning, the style and the exceptions; the one refusal has a tab, which the meaning holds as spaces. The exceptions are small (0.33% of the text): blank lines between blocks, heading line characters, and code indent of 3 against Ω's 4. Nothing is stored, and no write or view changed (task `261218-residual-rst`, closed). The second format shows the design is not Markdown-shaped, but some rST choices belong to more than one node (a heading's line character is per level; a literal block's `::` belongs to the paragraph before it), and the write-safety rule from slice 5b does not yet cover them. **Next in line (proposed):** slice 5e, which settles that reach and how a stored exception names its node. **An idea of mine:** let the style say whether lists are tight or loose, since real rST lists are often loose and the draft has no key for it. Parser fork did not move; nothing pushed. Maintenance count: 1.

*PM, 2026-12-18, fourth scheduled cycle (parser fork maintenance).*

**The Markdown parser Ω uses is up to date with upstream again, and nothing changed for an operator.** Upstream added three commits, none touching the parser, so Ω reads documents as before. Our six fixes are all still needed and carried unchanged, and `scripts/check.sh` passed against the result. Both fork branches are pushed (task `261013-panache-local-fixes`; run record `tasks/recurring/runs/261218-panache-fork-maintenance.md`). The fork's GitHub checks did not start for the new `main`; cause unknown, and the earlier runs had passed. **Next in line (proposed):** slice 5c of `261129-stage-1-styles`, rST under `community-rst`, the second format pair. Maintenance count: 0.

*PM, 2026-12-17, third scheduled cycle (styles: edits and the exceptions).*

**Edits now provably leave the style exceptions of other text alone.** A test over the project's Markdown files checks 17 kinds of write (delete, insert, replace, move, retype, quote, list, sections, task, split, merge) and finds no exception changed outside the part a write touches. Exceptions are tied to their block and to a place inside it, so nothing shifts when text moves. The catch: a write also affects the block after it (blank-line exceptions), the block holding it, and a renumbered list, so the rule is stated with that explicit reach, in the README under "After a write" (task `261217-residual-survives-writes`, closed). Nothing stored, no command changed. **Next in line (proposed):** slice 5c, rST under `community-rst`, the second format pair. Noted, not fixed: a write that leaves an empty block quote gives text the residual refuses. Parser fork did not move; nothing pushed. Maintenance count: 4, so the next cycle is a maintenance cycle.

*PM, 2026-12-17, second scheduled cycle (styles: the residual).*

**`omega residual STYLE.toml FILE.md` now shows where a CommonMark file departs from a style.** This is the first real step toward storing a style name plus exceptions instead of the whole source. For all but one Markdown file in the test set and the project (158 of 159), Ω can rebuild the file exactly from its meaning, the style and those exceptions. The exceptions are small. Most are blank lines, such as a list directly under its lead-in line. Nothing is stored yet, and no write or view changed (task `261217-residual-commonmark`, closed). Chosen because styles are the largest open uncertainty in the model. **Next in line (proposed):** edits keep the exceptions on text they did not touch (slice 5b of `261129-stage-1-styles`), since a stored form is only worth fixing after that. Also open: Ω misreads inline code wrapped over two lines (`261217-code-span-line-break`). One question is yours, when you want it: should "tight or loose list" be part of a document's meaning? **Idea of mine:** yes, because it changes how the page renders, so removing style exceptions should not be able to change it. Parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-17, scheduled cycle (adding to a document).*

**An agent can now add a list item or a new section to a file in one step: `omega insert [-w] FILE LIST_ROW end TEXT` and `omega insert-section [-w] FILE ROW end TITLE [TEXT]`** (task `261217-add-list-items-and-sections`, closed). Before, adding an item meant rewriting the whole list, and no command added a section. These are the commonest edits to a task list or a log. The new item copies the list's bullet or numbering, spacing and line endings, and `sub` adds under an item. Refused writes now give a reason in words with the row numbers you passed. These choices are **decided (cycle)**, README "Adding items and sections", for you to overturn. Left: the block view still adds no list items; an agent still cannot read one block's own bytes in full. **Next in line (proposed):** styles, slice 5 (`261129-stage-1-styles`: keep a style name plus its exceptions instead of the whole source as formatting), which your answer of 2026-12-16 unblocked and which is the largest open uncertainty. Parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-16, sixth scheduled cycle (everyday edits on real documents).*

**An agent can now tick a checkbox: `omega task [-w] FILE ROW open|done`.** It changes the one character in the box. Before, ticking a box through Ω either did nothing while reporting success, or wrote a second box, and the rST view dropped every box without saying so. Chosen because agents keep task lists as files of record, and nobody had tried the everyday edits end to end. The trial found that changing item text, adding a paragraph, changing a table cell, deleting and retitling all work (task `261216-task-item-checkbox-state`, closed). **Next in line:** there is no direct way to add an item to a list, and no command adds a section; the agent has to rewrite the whole list or go through `save-view`. **Proposed:** add-item is the next cycle's issue.

The finished style-config work is now on the main line (**decided (cycle)**; this settles question 1 of the entry below). Question 2 below is answered: the user removed `../panache` on purpose, and `../panache-omega` serves both jobs. Styles still wait on your answer to what proves a style that no external formatter produces. The `task` command and the choices behind it (boxes stay as text in rST under a `.. omega:tasks` comment) are **decided (cycle)**, README "Task items", for you to overturn if you like. Parser fork did not move; nothing pushed. Maintenance count: 1.

*PM, 2026-12-16, fifth scheduled cycle (parser fork maintenance).*

**The Markdown parser Ω uses is up to date with upstream again.** Upstream's four new commits change no parser code, so Ω reads documents as before; our six fixes are all still carried and `scripts/check.sh` passed against the result. Both fork branches are pushed (task `261013-panache-local-fixes`; run record `tasks/recurring/runs/261216-panache-fork-maintenance.md`). Maintenance count: 0.

**For the user:** (1) The finished style-config work (slice 3 of `261129-stage-1-styles`, jj change `sotmvzpk`) sits on a side branch, so the main line doesn't have it. This cycle left it alone; landing it will need a small workboard merge. **Proposed:** rebase it onto the main line. (2) The clone `../panache`, which `AGENTS.md` and the maintenance template describe, is not on disk. Was that on purpose?

*2026-12-16 (style configs, `261129-stage-1-styles` slice 3).*

**Ω can now read a style config, hash it and find it by selector**
(`omega-style`). Before, the accepted drafts were text nothing read. No write or
command changed, and the drafts aren't nameable styles. A style with Ω's own
rules needs no separate proof (tentatively decided by the user the same day):
slice 5's tests cover it.

*PM, 2026-12-16, fourth scheduled cycle (checked title edits in the block view).*

**Renaming a heading in the block view is now checked, like `omega replace`.** Before, a Markdown title edited to `- x` made the section vanish and the page said `ok`; now the page refuses in plain words and changes nothing (task `261216-block-view-checked-text-edits`; omega `405bff37`). **Then, on the user's yes (decided by the user, 2026-12-16):** a typed block edit that keeps the block the same kind is now checked too, and one that changes its kind is accepted with a note saying what it became; the task is closed. The Text pane stays unchecked. Also on the user's yes (2026-12-16), Enter in an rST list item in the page now starts the new line with the item's indent, so that typing is no longer refused there (task `261216-block-view-enter-indent`, closed). Undo and follow stay unchecked (**decided (cycle)**: they restore whole texts). **Added on the user's yes (2026-12-16):** Enter in an indented block now starts the new line with its indent, so an rST list item is no longer refused for that (task `261216-block-view-enter-indent`, closed; omega `c9905428`). Left: in rST, `::` typed before an indented block is still refused and the old text returns on leaving the box (omega `cd0606dd`). The PM reran the 54 wire tests (passed); the engineer ran `scripts/check.sh` (all but the page test inside the sandbox) and the 43 page tests outside it. Parser fork did not move; nothing pushed. Maintenance count: 4, so the next cycle maintains the fork.

*PM, 2026-12-15, third scheduled cycle (replacing a block in the file's own format).*

**An agent can now change a paragraph, a code block or a heading title in the file itself: `omega replace [-w] FILE ROW TEXT|-`** (task `261215-cli-replace-own-format`, closed; omega `e1f7a0cb`). Before, the only own-format edits were delete plus insert, and a heading could not be renamed at all. Now the edit is accepted only when the document reads back as the old one with just that block changed; otherwise it says why and changes nothing. A heading is retitled from its `Title` row and keeps its markers (**decided (cycle)**, README "Replacing a block in the file's own format"). The engineer read the bytes on copies of `AGENTS.md`, a CRLF file and an rST file; over the corpus, 164 of 165 Markdown paragraphs and 167 of 197 rST paragraphs were replaced (the 30 refused all end in `::`, correctly). `scripts/check.sh` passed and the PM reran the 24 new tests (passed). Left: the block view's heading edit is still unchecked, and replacing a whole section or list item as one unit is refused. Styles still wait on your review of the drafted config. Parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-15, second scheduled cycle (finding the row to edit).*

**An agent can now see what each row holds before it edits: `omega sem --text FILE`** (task `261215-sem-text-listing`, closed; omega `13a2b491`). Before, `sem` gave only kinds and byte ranges, so an agent had to count rows and offsets by hand to use `--write`. Each row now also shows an excerpt of its text on one line (control characters escaped, cut at 72 characters; locked and opaque blocks show only a marker). Plain `sem` is unchanged (**decided (cycle)**, README "Listing rows with text"). The engineer ran the loop on copies: list, then `delete --write` and `put --write`, and the edited bytes were exactly the intended block; the PM reran the eight new tests (passed) and read the listing of `AGENTS.md`. Left: inline rows are listed too (a `--blocks` filter is a small follow-on if the noise costs), and no real locked file was listed. Big-picture check: styles are the larger open uncertainty but wait on the user's review of the drafted config schema, so this was the next actionable operator gap. Parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-15, scheduled cycle (writing the file).*

**An agent can now apply a checked edit to the file itself: `--write` (`-w`) on `delete`, `insert`, `move`, `split`, `merge`, `retype`, `shift`, `put`, `put-insert` and `save-view`** (task `261215-cli-write-in-place`, closed; omega `f27db541`). Before, every command only printed the result, so no agent could change a document of record through Ω. Now a refused edit leaves the file untouched, an accepted one replaces it atomically with its permissions kept, and the write is refused if the file changed since it was read. Without the flag nothing changes (**decided (cycle)**, README "Writing the file"). The engineer's operator run on copies of `AGENTS.md` and a CRLF corpus file showed the bytes as expected; `scripts/check.sh` passed and the PM reran the ten new tests (passed). Left: no lock against a writer in the last instant before the rename, and ownership and hard links are not kept; both are recorded in the task. Parser fork did not move; nothing pushed. Maintenance count: 1.

*PM, 2026-12-14, second scheduled cycle (saving a whole edited view, verified).*

**An agent that edits one paragraph and adds or removes a neighbouring one can now save the whole edited view** (`omega save-view`; task `261214-save-whole-edited-view`, open; omega `35727692`). Before, such a save was refused as an unclear run of blocks. Blocks of the same kind that share at least half their words are now paired in order, and a tie is still refused (**decided (cycle)**, README "Saving a whole edited view"). Over 59 neighbouring paragraph pairs from the corpus, the three refused cases now save 51, 56 and 57 times; no save that worked before changed, and a one-block edit still equals `put` in 341 of 341 cases. The full `scripts/check.sh` now passes (it could not finish last time for lack of docutils). Left: Q6, the rewrite threshold, and acceptance of the README section, both yours; and `COPYING.rst` viewed as Markdown, where a delete and a two-paragraph put are refused, which belongs to `261129-foreign-view-writes`. The parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-14, scheduled cycle (saving a whole edited view).*

**An agent can now edit the whole rST (or Markdown) view of a document and save it back, and only the blocks it changed are touched** (`omega save-view FILE EDITED`; task `261214-save-whole-edited-view`, open; omega `448a4dae`). Before, only one block at a time could be written through a view. Saving an unedited view gives the document back byte for byte on every corpus document, and a one-paragraph edit matches the single-block write in every case tried (341 cases). A changed heading, an unclear run of blocks, or a rewrite (4 or more blocks, over half replaced) is refused whole, with a reason. Chosen because the styles work waits on your review of the drafts, and this is the missing step between views and agents editing through them. Left: `scripts/check.sh` did not finish in the sandbox (docutils missing), so rerun it where docutils is installed before closing; your review of the proposed README section and of the rewrite guard (Q6 stays open); and whether to pair blocks by similarity so more saves are accepted. The parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-13, scheduled cycle (CRLF text in cross-format writes).*

**Writing rST text into a Markdown file with CRLF line endings now works.** Before, any multi-line rST block put into such a file was refused, so operators with Windows-authored Markdown could not write across formats at all. The cause was in the Markdown carrier reader: it kept the host's line-end character in the carried text, so the check saw different text. It now treats the host's ending as trivia and gives back the text as written (omega `1fc3b103`; **decided (cycle)**, README "Foreign view" and "Line endings"). The refusals in the rST-into-Markdown corpus went from 19 to 0. The engineer read the bytes with `cat -et` and ran `scripts/check.sh` (passed); the PM reran the `putget` and `crlf` tests (passed). Left: carried text that had its own CRLF reads back as LF inside a CRLF host (lightly tested), and the README's rST-host column of counts is unrefreshed; both stay in `261129-foreign-view-writes`. Nothing waits on the user. The parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-13, scheduled cycle (added-line endings in mixed documents).*

**A line a structured write only adds now takes the ending of the line before it in a mixed document** (omega `26aa4f47`; task `261201-line-ending-dialects` closed the same day, its two remainders moved to `261129-stage-1-styles`). This is the README's Text pane rule applied to `split`, `move`, `insert` and `put-insert`, so one rule covers both surfaces (**decided (cycle)**, README "Line endings"; (c) and (d) agreed on every constructed case). Uniform LF, uniform CRLF and no-line-break files are unchanged. The engineer ran `scripts/check.sh` (passed) and read the bytes before and after with `cat -et`; the PM reran the md and rST `crlf` tests (passed). A first version turned two foreign-text `put-insert` writes into refusals (CRLF carrier comments do not decode); the rule is now a preference that never refuses what was accepted before, and the decoder fix belongs to `261129-foreign-view-writes`. Left in the task: writing a lone CR as an added line's ending, and whether a style can say which ending a section uses (`261129-stage-1-styles`); close or split the task when those are judged. Nothing waits on the user. The parser fork did not move; nothing pushed. Maintenance count: 1.

*PM, 2026-12-12, scheduled cycle (line endings in mixed documents).*

**`split` and `retype` in a CRLF section of a mixed document now keep the ending of the lines they rewrite** (omega `f6983e16`; task `261201-line-ending-dialects` stays open). The README rule that a line an edit leaves alone keeps its ending now holds for these writes, in Markdown and rST (**decided (cycle)**, README "Line endings"). The engineer ran `scripts/check.sh` outside the sandbox (passed) and showed the bytes before and after; the PM reran the six new CRLF tests (passed). Left: the ending of an added line (the blank line `split` or `move` adds) is still `\n` in a mixed document, which waits on options (a) to (d) in the task; `put` of several lines is a text-edit rule, not a bug. Nothing waits on the user beyond that existing choice. The parser fork did not move; nothing pushed. Maintenance count: 4, so the next cycle is the parser fork maintenance cycle.

*PM, 2026-12-12, scheduled cycle (tab in text through rST).*

**A tab in paragraph or heading text now survives rST in the `omega-nest` carrier (`<tab/>`), and the named loss `rst/tab-expanded` is retired** (omega `1c392f30`; task `261205-rst-view-silent-meaning-changes` stays open). This carries out the decided (cycle) choice of earlier today; the notation is **proposed** (README "Tab in text, in rST"). Engineer's numbers over 15,145 real documents, meaning changed (CommonMark / GFM / Pandoc): 14 / 13 / 24 to 3 / 2 / 13, tab cause 11 each to 0, byte-exact unchanged, no panic. `scripts/check.sh` passed (engineer, outside the sandbox); the PM reran only the `cross` tests (passed), not the measurements. The rST-only reader sees a literal `<tab/>` where the tab was; the README section says how to back it out. Left: lone CR (`261201`), Pandoc-only raw HTML and link-title residue, emphasis respelled, a few compound documents. Nothing waits on the user. The parser fork did not move; nothing pushed. Maintenance count: 3.

*PM, 2026-12-12, scheduled cycle (link title through rST).*

**A titled Markdown link now survives rST in the `omega-nest` carrier (`<a href="…" title="…">`), and the named loss `rst/link-title-dropped` is retired** (omega `5904eb0a`; task `261205-rst-view-silent-meaning-changes` stays open). This carries out the user's 2026-12-11 decision; the notation is **proposed** (README "Link title in rST"). Engineer's numbers over 14,984 real documents, meaning changed (CommonMark / GFM / Pandoc): 15 / 14 / 25 to 14 / 13 / 22, link title cause 1 / 1 / 3 to 0, byte-exact unchanged, other causes the same count (checked per cause, not per document). `scripts/check.sh` passed outside the sandbox; the PM reran the new `cross` test (passed), not the measurements. The rST-only reader sees a role in place of a hyperlink for a titled link; untitled links are unchanged. Left: tab in text (user-pending), lone CR (`261201`), emphasis respelled, a few parser-boundary documents. **Update, 2026-12-12 (user):** link title notation ratified, edge-space carrier kept, tab in text left to the cycle (decided (cycle): a carrier, next slice). New escalation threshold in `AGENTS.md`. Nothing waits on the user. The parser fork did not move; nothing pushed. Maintenance count: 2.

*PM, 2026-12-11, second scheduled cycle (raw HTML and link title documents).*

**The remaining raw HTML documents of `261205-rst-view-silent-meaning-changes` are examined; two causes are fixed and the task is down to items that wait on others** (task stays open). An HTML comment with a space before it (Pandoc reads it as inline) is written back with that space; a hard break inside emphasis that also holds inline HTML now travels in the `omega-nest` carrier (`<br/>`); both **proposed** in the README. Engineer's numbers over 15,213 real documents, meaning changed (CommonMark / GFM / Pandoc): 19 / 18 / 31 to 19 / 18 / 30, none newly changes, byte-exact unchanged; the rST -> Markdown -> rST trip over 917 files is identical before and after; `scripts/check.sh` passed outside the sandbox. Left in Pandoc: tab in text 15 (user-pending), lone CR 4 (`261201`), link title 3, one unclosed `<div>` in a list item (a parser extent matter, recorded). **For the user:** should a link's title ride the `omega-nest` carrier, with the rendering cost of an interpreted-text role in place of a hyperlink (question in the task), or stay the named loss `rst/link-title-dropped`? The earlier questions stand (edge-space carrier; tab in text). The parser fork did not move; nothing pushed. Maintenance count: 1.

*PM, 2026-12-11, scheduled cycle (hard break beside a carrier).*

**A hard line break next to a carried line end now survives rST** (omega `f13c197c`; task `261205-rst-view-silent-meaning-changes` stays open). The `.. omega:hard-breaks` comment was dropped when the paragraph held a carrier, literal, math or opaque node with a line end; it is kept now, with no new encoding (README "Hard line breaks in rST", **proposed**). Engineer's numbers over 14,231 real documents: Pandoc meaning changed 34 to 30, CommonMark 19 and GFM 18 unchanged, none newly changes; `scripts/check.sh` passed outside the sandbox. The PM reran the new test (passed), not the measurements. Largest remainder in every flavor: tab in text (15), still the named loss `rst/tab-expanded`; Pandoc-only: raw HTML 6 (not examined), lone CR 4, link title 3. The parser fork did not move; nothing pushed. **For the user:** the earlier questions stand (edge-space carrier; tab in text). Maintenance count: 4, so the next cycle is the parser fork maintenance cycle.

*Engineer, 2026-12-14, scheduled maintenance cycle (parser fork).*

**`omega` in `../panache-omega` is now `069267c2`: upstream `08a6c18c` (14 commits past `e65ecf1c`, `panache-parser` 0.38.0, only the crate's version and changelog changed) plus our six patches, all still needed** (old tip `omega-pre-08a6c18c` at `fce08a02`, which is also the fork's `omega`; run record `tasks/recurring/runs/261214-panache-fork-maintenance.md`; task `261013-panache-local-fixes`). The parser sources are identical to the last cycles, so no real-document comparison was needed. Fork tests 8131 passed; check, clippy and fmt clean; `scripts/check.sh` passed outside the sandbox, 41 page tests. The fork's `main` was fast-forwarded to `08a6c18c`. Not pushed: the fork's `omega` (`--force-with-lease` on `fce08a02`) waits for the PM. Maintenance count: 0.

*Engineer, 2026-12-13, scheduled maintenance cycle (parser fork).*

**`omega` in `../panache-omega` is now `fce08a02`: upstream `e65ecf1c` (one commit past `b4b86f13`, npm lock files only) plus our six patches, all still needed** (old tip `omega-pre-e65ecf1c` at `fbc91a41`, which is also the fork's `omega`: the push of 2026-12-11 landed, and so did the fast-forward of `main` to `b4b86f13`; run record `tasks/recurring/runs/261213-panache-fork-maintenance.md`; task `261013-panache-local-fixes`). The parser sources are identical to the last two cycles, so no real-document comparison was needed. Fork tests 8117 passed; check, clippy and fmt clean; `scripts/check.sh` passed outside the sandbox, 41 page tests. **Pushed by the PM, 2026-12-13:** the fork's `omega` (`--force-with-lease` on `fbc91a41`, now `fce08a02`) and `main` (fast-forward `b4b86f13` to `e65ecf1c`); the fork's workflow runs were not checked (the sandbox failed TLS to the API). Maintenance count: 0.

*PM, 2026-12-10, third scheduled cycle (lone CR, parse-check self-test).*

**Lone CR line endings are not an Ω defect: `omega-md` (CommonMark, GFM) and `omega-rst` already read a lone CR as a line end, and the two real documents showed as misread only because `tools/md_parse_check.py` and its probe numbered lines by LF** (omega `5548049b`; task `261126-lossy-markdown-parses` stays open). Fixed the numbering, repaired `--self-test` (it failed all 14 cases; now passes in release and debug under `/usr/bin/python3`) and pinned the reading with tests in both crates. Engineer's numbers: over 14,059 real documents no CommonMark document differs; `scripts/check.sh` passed, the page tests outside the sandbox. The PM reran the two new `crlf` tests (passed), not the measurements. Not added to `scripts/check.sh`: the self-test needs `cmark-gfm`, `pandoc` and `markdown_it` (engineer's call). Still open: structured writes add `\n` to a lone-CR document (`261201-line-ending-dialects`; no real document motivates it). The parser fork did not move; nothing pushed. **For the user:** nothing blocking. Maintenance count: 3.

*PM, 2026-12-10, second scheduled cycle (edge spaces, heading hard breaks).*

**Three more ways a real Markdown document changed meaning through rST are closed** (omega `c91b85d0`; task `261205-rst-view-silent-meaning-changes` stays open). An emphasis or strong span with a space at its inner edge (Pandoc) now takes the `omega-nest` carrier; a hard break in a heading is marked `h` in `.. omega:title-breaks`; spaces after a hard break are no longer text in the Markdown reader (the cause was there). Engineer's numbers over 14,384 real documents, meaning changed (CommonMark / GFM / Pandoc): 25 / 24 / 71 to 19 / 18 / 34, none newly changes, byte-exact unchanged; `scripts/check.sh` passed outside the sandbox. The PM reran the `cross` and `losses` tests (passed), not the measurements. The edge-space carrier is **proposed**. **For the user:** (1) the carrier shows rST readers an interpreted-text role instead of bold; an idea of the engineer's is a paragraph-level comment that keeps the bold, more code and paragraphs only; keep the carrier? (2) tab in text (15 documents, pasted tool output) stays a named loss `rst/tab-expanded`; an idea of the engineer's is for Ω's rST reader to keep a tab as its value, which departs from docutils' reading and changes a documented policy. The parser fork did not move. Maintenance count: 2.

*PM, 2026-12-10, scheduled cycle (hard line break through rST).*

**A hard line break in a paragraph now survives the trip through rST** (omega `14b6eb52`; task `261205-rst-view-silent-meaning-changes` stays open). The rST view writes `.. omega:hard-breaks 0 2` above the paragraph, numbering the line ends that were hard; the encoding is **proposed** (README "Hard line breaks in rST"). Engineer's numbers over 14,058 real documents, meaning changed because of a hard break: 44 / 44 / 48 to 2 / 2 / 4 (CommonMark / GFM / Pandoc); none newly changes; `scripts/check.sh` passed outside the sandbox. The PM reran the `omega-rst` and `omega-cli` tests (all passed), not the measurements. Left: a hard break inside a setext heading (2 documents), a space after a break (CommonMark 636, 637), tab in text, and in Pandoc a space at the inner edge of emphasis. **For the user:** docutils renders the break as a space, so an rST-only reader does not see it; the visible alternatives (a `|br|` substitution, or reading line blocks as paragraphs) are bigger changes. An idea of mine: keep the comment, since it is inert and exact. The parser fork did not move; its `omega` (`3eebbae4`) and `main` (`8dd5c511`) are already on the fork. Maintenance count: 1.

*Engineer, 2026-12-11, scheduled maintenance cycle (parser fork).*

**`omega` in `../panache-omega` is now `fbc91a41`: upstream `b4b86f13` (one commit past `8dd5c511`, a lock file only) plus our six patches, all still needed** (old tip `omega-pre-b4b86f13` at `3eebbae4`, which is also the fork's `omega`; run record `tasks/recurring/runs/261211-panache-fork-maintenance.md`; task `261013-panache-local-fixes`). The parser sources are identical to the last cycle, so no real-document comparison was needed. Fork tests 8117 passed; `scripts/check.sh` 1088 passed, 41 page tests. Not pushed: the fork's `omega` (`--force-with-lease` on `3eebbae4`) and `main` (a fast-forward from `8dd5c511`) wait for the PM. Maintenance count: 0.

*Engineer, 2026-12-09, scheduled maintenance cycle (parser fork).*

**`omega` in `../panache-omega` is now `3eebbae4`: upstream `8dd5c511` (38 commits on, `panache-parser` 0.37.1) plus our six patches, all still needed** (old tip `omega-pre-8dd5c511` at `7ae17061`; run record `tasks/recurring/runs/261209-panache-fork-maintenance.md`; task `261013-panache-local-fixes`). Not pushed: the fork's `omega` (`--force-with-lease` on `7ae17061`) and `main` (a fast-forward from `ac0bd340`) wait for the PM. Fork tests 8117 passed; `scripts/check.sh` 1079 passed, 41 page tests; over 13,974 real documents nothing newly fails to print back or panics, and 3 documents now agree with `cmark-gfm`; over 919,660 generated inputs nothing newly fails, CommonMark and GFM readings only move toward the references, and Pandoc moves toward `pandoc` in most (1,906 and 127 of 2,500 sampled) with 22 of the sample to a different mismatch (footnote definition before a `<div>`). The `omega-md` pin is now `=0.37.1`. Maintenance count: 0.

*PM, 2026-12-09, second scheduled cycle (heading over several lines through rST).*

**A line break inside a heading now survives the trip through rST** (omega `f4b4aac8`; task `261205-rst-view-silent-meaning-changes` stays open). The rST view writes a `.. omega:title-breaks N...` comment above a one-line title; the name was accepted by the user on 2026-12-09, the format is **proposed** (README "Heading over several lines in rST"). Engineer's numbers over 13,640 real documents, meaning changed: CommonMark 117 to 57, GFM 100 to 56, Pandoc 104 to 104 (one document still shows the heading cause, not looked into). The PM reran the `cross` and `losses` tests, not the measurements; the engineer ran `scripts/check.sh` outside the sandbox (passed). **Next:** hard line break (44 to 48 documents, already reported on standard error), tab in text, and in Pandoc a space at the inner edge of emphasis (34). Maintenance count: 4, so the next cycle is the parser fork maintenance cycle.

*PM, 2026-12-09, scheduled cycle (Pandoc lettered and Roman lists).*

**Pandoc `a.`, `A)`, `(a)`, `i.`, `#.` and `(1)` lists are now ordered lists with `pandoc`'s `enumtype` and `start`, and `view --as rst` no longer writes bullets for them** (omega `a563f210`, `73f999c4`; task `261208-pandoc-fancy-lists-read-as-bullets` closed). The Pandoc Markdown view writes native markers where they read back, else the `omega:enumtype` annotation; the delimiter is trivia (both **decided** by the engineer within the task). Engineer's numbers: of 702 generated first markers, none Ω reads differs from `pandoc` 3.14 (28 are read as text, where `pandoc` reads a list); Pandoc cross-trip over 13,566 real documents changed 100 to 99, with the bullet-list cause gone and none new; `scripts/check.sh` passed outside the sandbox. The PM reran the `omega-md` tests (all passed), not the measurements. Left over, in new task `261209-pandoc-list-boundaries-in-parser` (parser level, low priority): a list starting on a lone `v`, `x`, `l` or `m` splits or joins differently from `pandoc`, and `iiii.` and `#)` are read as text. **For the user:** where named losses are reported, still unanswered. **Next:** the remaining causes in `261205-rst-view-silent-meaning-changes` (a heading over several lines is the largest). Maintenance count: 3.

*Assistant, 2026-12-08 (bare schemes in GFM).*

**GFM now links the bare addresses `cmark-gfm` links and no others** (user's decision: "Match cmark-gfm"; fork `7ae17061`, draft 27, unposted). `ssh://` and `file://` are text too, which the question as asked did not say. `scripts/check.sh` passed (1073 tests, 41 page tests). `www.` and plain email addresses are still not linked. This answers the question in the entry below. Not a scheduled cycle, so the maintenance count stays 2.

*PM, 2026-12-08, scheduled cycle (changes made on the way back from rST).*

**Fewer documents now change meaning on the trip back from rST, which `view --as rst` does not check** (omega `cc29112a`, `4b25540e`, `68b155f6`; task `261205-rst-view-silent-meaning-changes` stays open). Fixed: a GFM bare URL read differently from `cmark-gfm` (cause 27), a final newline added after a carried block (28), and a link title or destination over lines taking in the `>` or list indentation. `omega` in `../panache-omega` is `301f02d1` (three new patches, drafts 24 to 26, unposted; old tip `omega-pre-gfm-bare-uri`), pushed to the fork by fast-forward from `af15a5fb`. Engineer's numbers over 13,531 documents with final newlines added: changed only on the way back 11 / 26 / 24 to 2 / 2 / 9 (CommonMark / GFM / Pandoc), none newly changes; `scripts/check.sh` passed. Trade: of 300,000 generated GFM inputs, 170 stop agreeing with `cmark-gfm` on link addresses and about 600 that differed differ more. The PM reran the `omega-md` and `omega-cli` tests (280 passed), the spec gate and a synthetic GFM trip, not the measurements. The GFM view writes an address that is text as `http\://` (**proposed**). **For the user:** whether GFM links bare `tag:`, `data:` and `doi:` as Ω does now, or as `cmark-gfm` does not (cause 33; the engineer proposes following `cmark-gfm`, which reverses an upstream choice). **Next:** an idea of mine: `261208-pandoc-fancy-lists-read-as-bullets`, since a lettered or Roman list silently becomes bullets (9 real documents). Maintenance count: 2.

*Assistant, 2026-12-08 (loss codes on view output).*

**`omega view --as` now names on standard error what its printed text loses** (user's decision: on view output; README "Loss codes", `docs/loss-codes.md`; task `261205-rst-view-silent-meaning-changes` stays open). Over 13,265 real documents 93 to 117 report something, depending on the flavor, and none whose rST means something else is silent. The code names and the `meaning-changed` fallback are **proposed**. Not covered: changes made only by the Markdown view on the way back (25 to 44 documents), and `get`. **Next:** an idea of mine: cause 27 (a bare URL in GFM), which is one of those silent trips back. Not a scheduled cycle, so the maintenance count stays 1.

*PM, 2026-12-08, scheduled cycle (Markdown view spellings).*

**Four ways the Markdown view changed a document's meaning on the trip through rST are fixed** (nested or neighbouring emphasis, a multi-line code span or inline whose line opened a fence, and Pandoc list markers in text; omega `c72e719e`; task `261205-rst-view-silent-meaning-changes` stays open). Engineer's numbers over 13,065 real documents: meaning changed 130 / 129 / 126 to 127 / 125 / 111 (CommonMark / GFM / Pandoc), none newly changes by Ω's measure. One document reads worse in `cmark-gfm`, because a parser misreading of `**\\*\\*.*` was being cancelled by the old view (a parser lead, recorded in the task). To choose a spelling the view now reads a risky paragraph back with Ω's reader (**proposed**). Emphasis nested five or more deep is still misread. The PM reran `scripts/check.sh` in the sandbox (local pre-flight hook skipped): 1063 passed, 0 failed, 4 ignored, spec gate clean, stopping when Chrome didn't start; timed stress inputs (under half a second at worst); not the measurements. The parser fork did not move. **Next:** the user's answer on where named losses are reported. Without it, an idea of mine: cause 27 (a bare URL after an escape read differently in GFM, 11 real documents on 2026-12-07), ahead of the `[x]:)` definition fault named below, which no measured real document showed. Maintenance count: 1.

*Assistant, 2026-12-08 (code language through rST).*

**A code block's language now survives the trip through rST**, written as `.. code:: python` (user's decision; task `261205-rst-view-silent-meaning-changes` stays open). Real documents that come back with another meaning fell from about 5.6% to about 1.0% of 12,903, with none newly changed. The accepted cost: docutils without Pygments warns and shows the directive's source. **Next:** where named losses are reported, still for the user; the largest remaining cause is a heading over several lines. Not a scheduled cycle, so the maintenance count stays 0.

*PM, 2026-12-08, scheduled cycle (parser fork maintenance).*

**`omega` in `../panache-omega` is now `af15a5fb`: upstream `ac0bd340` (55 commits on) plus our two patches, both still needed** (omega `8a3061c2`, `b36ab5a3`; old tip `omega-pre-ac0bd340`; run record `tasks/recurring/runs/261208-panache-fork-maintenance.md`). Pushed to the fork with `--force-with-lease` on `aa6c0807`, and the fork's `main` fast-forwarded to `ac0bd340`; its `Build and Test` and `Lint` runs passed, publishing jobs skipped, no release or pull request. The fork also runs upstream's scheduled workflows; the `Smoke Test` run of 2026-12-07 failed at a step that comments on issues (the fork has issues disabled). Engineer's numbers: fork tests 8049 passed; `scripts/check.sh` 1055 passed, the 41 page tests run outside the sandbox; over 12,776 real documents no CommonMark or GFM reading changes and 3 Pandoc documents now agree with `pandoc`. On generated inputs some CommonMark readings moved away from cmark-gfm, where upstream now treats `[^1]:` as an ordinary reference label and so meets older reference-definition faults. The PM verified tips, messages, the pushes, the `omega-md` tests (138 passed) and the spec gate, not the other numbers. **Next:** the questions for the user in the entry below still wait (the code language through rST first). Without an answer, an idea of mine: fix the parser accepting `[x]:)` as a definition, since the text disappears from Ω's views. Maintenance count: 0.

*PM, 2026-12-07, scheduled cycle (the rST trip over real documents).*

**About 5.6% of real Markdown documents come back from rST with another meaning, and for most of them the only cause is that the rST view leaves out a code block's language** (task `261205-rst-view-silent-meaning-changes`, stays open; omega `cacd71c8`, `133df2ea`; measure with `tools/md_parse_check.py cross`). Of 12,631 documents, 708 change in GFM and 660 in Pandoc (PM's rerun); the engineer measured 709 in CommonMark. Four smaller view bugs found this way are fixed: a quote at the start of a document taken into the role declaration, text such as `:1:` joining a carried role, and `:name:` and `@name` read as an emoji or a citation. The PM reran the measurement, the `cross` tests and two of the fixes; the full `scripts/check.sh` and the rST to Markdown measurement are the engineer's. The parser fork did not move. **For the user:** (1) whether the code language gets an encoding or stays a named loss. An idea of mine: encode it, because it accounts for most changes real documents meet and a loss code would only report them; the engineer's proposed spelling (a class on `.. code::`, no highlighting in rST) is in the task. (2) Where named losses are reported, as before. **Next:** that answer; without it, the bare URL reading difference in GFM (a parser lead) or cause 21. Maintenance count: 4, so the next cycle is the parser fork maintenance cycle.

*Assistant, 2026-12-08 (byte order mark).*

**A file that starts with a UTF-8 byte order mark now reads and edits like the same file without it**, in Markdown and rST (the user asked; task `261126-lossy-markdown-parses` stays open). Before, its whole first block was read as plain text. `scripts/check.sh` steps all pass, the 41 page tests run outside the sandbox. **Next:** the other items of that task's ranking (`md_parse_check.py --self-test` fails; lone CR line endings). Still for the user: where named losses are reported. Not a scheduled cycle, so the maintenance count stays 3.

*Assistant, 2026-12-07 (linked badges through rST).*

**A linked badge, and any image, footnote reference, reference link or equation inside emphasis, strong or link text, now survives the trip through rST** (user's decision: "Add a carrier"; task `261205-rst-view-silent-meaning-changes` stays open). The rST text shows the carrier's notation and no image. Spec examples whose meaning changes: 30 to 28, Pandoc 50 to 48, none new; `scripts/check.sh` steps all pass, the 41 page tests run outside the sandbox. **Next:** the byte order mark (entry below). Still for the user: where named losses are reported, for causes 3, 7 and 16 to 20. Not a scheduled cycle, so the maintenance count stays 3.

*PM, 2026-12-07, second cycle of that date (indented `#` lines in Pandoc).*

**The Pandoc flavor no longer opens a section at an indented `#` line that `pandoc` reads as text** (omega `5ed311dd`; fork `aa6c0807`, draft 23, unposted; `omega` pushed to the fork, fast-forward from `72809355`, old tip `omega-pre-indented-atx`; task `261126-lossy-markdown-parses` stays open). Engineer's numbers over 12,062 real documents: Pandoc differences from `pandoc` fell from 36 to 18, CommonMark and GFM unchanged; CommonMark's 18 are 16 where markdown-it agrees with Ω and 2 with lone CR line endings, which Ω does misread; `scripts/check.sh` 1046 passed, the 41 page tests run outside the sandbox. Trade: 2 of 60,000 generated inputs stop agreeing with `pandoc`. The PM ran the fork's parser tests (3893 passed), the `omega-md` tests, the spec gate and a minimal document, not the measurements. The two older misreadings named as next in the 2026-12-03 entries no longer reproduce (engineer, 18 inputs). **Next:** a UTF-8 byte order mark hides a file's first heading in all three flavors (the PM reproduced it in the default flavor). Moving the indented paragraph itself is now refused as `Inexpressible`. The user questions of the entry below still wait. Maintenance count: 3.

*PM, 2026-12-07 (rST view meaning changes, second slice).*

**An escaped `!` before a link, an empty ordered-list item, a heading ending in `#` and a link with no text now survive the trip through rST**, and in GFM an rST role comes back as a role (omega `713d7a9f`, `da748b92`; task `261205-rst-view-silent-meaning-changes` stays open). Engineer's numbers: spec examples whose meaning changes fell from 34 to 30 (CommonMark and GFM flavors) and 56 to 50 (Pandoc) on the CommonMark spec, none new; `scripts/check.sh` 1044 passed, with the 41 page tests run outside the sandbox. The PM reproduced four of the fixed inputs, not the numbers. **For the user:** (1) README "Loss codes" lets only explicitly lossy views emit codes, and `view --as rst` is a partial view, so the decision of 2026-12-06 (named losses for the rest) has no place to report them yet; the task has a **proposed** note. (2) Cause 15 (an image, reference, footnote or equation inside emphasis or link text, such as a linked badge, comes back as literal text) is likely in real documents. An idea of mine: give it a carrier, because a named loss would still leave a badge broken in the view. **Next:** that answer; cause 21 is a small bug that needs none. Maintenance count: 2.

*PM, 2026-12-06 (the spec print-back gate).*

**`scripts/check.sh` now fails when a CommonMark or GFM spec example doesn't go through `omega-md` cleanly** (omega `92cb98e6`; the user's decision of that date; task `261204-spec-examples-as-oracle` stays open). It covers 1,324 examples in three flavors, and fails on a print-back failure, a panic, an abort or a locked part. A failed fetch of the pinned specs fails too; `--skip-spec-examples` skips on purpose. Counting a locked part as a failure is the engineer's choice, **proposed**. The PM ran the gate (all clean) and the self-test, and saw the skip run stop at Chrome in the sandbox; the red cases and the full run outside the sandbox are the engineer's. There is no CI configuration, so behaviour there is untested. The README's status now names four open rST view meaning changes, which the PM reproduced. **Next:** those causes (`261205-rst-view-silent-meaning-changes`). An idea of mine: take cause 8 (an escaped `!` before a link comes back as an image) first, since an escape in the Markdown view should fix it with no loss code, while the causes decided as named losses wait on loss codes existing. Maintenance count: 1.

*PM, 2026-12-06 (the parser trial landed).*

**`omega` in `../panache-omega` is now `72809355`** (upstream `80c2e399` plus one commit, the GFM pipe-table fix; old tip `omega-pre-80c2e399` at `410947ca`; omega `eb4eedb66d87`, `8a4d34aed34b`). It was pushed to the fork with `--force-with-lease`; the fork's `main` was already `80c2e399`. The tests that pinned parser failures now fail on a marked input through the `test-failures` feature of `omega-md`, and `crates/omega-md/tests/canary.rs` lists real parser misreads (none for CommonMark and GFM; three Pandoc inline panics). Engineer's numbers: `cargo test --workspace` 1037 passed; `scripts/check.sh` exit 0; spec examples 0 print-back failures in all flavors (was 1); of 11,559 real documents none fails to print back in CommonMark or GFM, Pandoc 3 panics as before. The PM verified commits, the tip, the commit message and the push, not the numbers. **Next:** the print-back gate in `scripts/check.sh` (`261204-spec-examples-as-oracle`); then the remaining rST view causes. Maintenance count: 0.

*PM, 2026-12-06 (rST view silent meaning changes, causes 1, 2, 4, 5).*

**The rST view no longer silently changes an empty quote, a link with no destination, or a code span rST can't hold** (omega `eeda616ea18b`, `8ed78e19fd59`; task `261205-rst-view-silent-meaning-changes` stays open). Each now takes a carrier (`.. omega:md:BLOCK_QUOTE`, `omega-nest` for the link and the code span), so nothing is lost and no loss code was added. Engineer's numbers: spec examples whose meaning changes fell from 52 to 33 (CommonMark spec, CommonMark and GFM flavors), 50 to 32 (GFM spec), 79 to 58 and 77 to 57 (Pandoc flavor); 8,344 generated code spans came back unchanged; `scripts/check.sh` exit 0. The PM verified commits and diff stat, not the numbers. **To check:** the engineer re-pinned four refusal counts in `crates/omega-cli/tests/putget.rs` (rST to Markdown `Hidden` 25 to 24, `Inexpressible` 11 to 13; Markdown to rST `Untranslatable` 21 to 20) with an untraced explanation. Still open: causes 3, 6, 7, 8, 11 and a known-mismatch list. Maintenance count: 3.

*PM, 2026-12-05, third cycle of that date (spec examples across formats).*

**The Markdown to rST to Markdown trip now has a measurement over the spec examples** (omega `577a0d3db5df`, task `261204-spec-examples-as-oracle` stays open; new task `261205-rst-view-silent-meaning-changes`, `58167c4ff466`). Engineer's numbers: of 1,324 inputs per flavor none panics, is refused or is read with a locked part; the meaning changes in 50 to 52 per flavor for CommonMark and GFM, 77 to 79 for Pandoc, and in 51 of 52 CommonMark cases the rST text itself already means something else. Causes include a code span rST cannot hold becoming plain text, a lone `>` giving an empty file, and `[a]()` losing its link. One small bug was fixed (emphasis holding only emphasis printed as strong). The PM verified the commits and that no spec text is tracked, not the numbers. **For the user:** which causes get an escape hatch and which a named loss (an idea of mine: code spans and the two cases where a whole node vanishes first), and whether the spec runs become a `check.sh` gate. The parked maintenance decision still waits. Maintenance count: 2.

*PM, 2026-12-05, second cycle of that date (spec examples run through `omega-md`).*

**The CommonMark and GFM spec examples now run through the parser** (omega `4c402a7d`, `63ee4330`; task `261204-spec-examples-as-oracle`, stays open; tool `tools/spec_examples.py`, which fetches the specs into git-ignored `third_party/specs/`, so no spec text is committed). Engineer's numbers: of 1,324 spec inputs per flavor `omega` (`410947ca`) fails to print back 1 (CommonMark example 143, GFM 113, a fence with two or more spaces or a tab before the info string; none of 10,706 real documents had it), and the trial parser (`72809355`) 0; nothing panics on either. cmark-gfm matches the GFM spec on 670 of 670 and the CommonMark 0.31.2 spec on 641 of 652. The PM verified the commits and that nothing is committed from the specs, not the numbers. **Waiting on the user:** the parked maintenance decision (`tasks/recurring/runs/261205-panache-fork-maintenance.md`: land the trial and rewrite about 43 tests that pin parser failures, or stay on `omega`); this measurement is the first where `omega` is behind the trial. Also open: whether spec text may ever be committed (licence), whether the spec run becomes a `check.sh` gate, and installing `markdown-it-py` to finish Spike B. Maintenance count: 1.

*PM, 2026-12-04, second cycle of that date (GFM tables that ended early).*

**A GFM pipe table now continues over a line with no pipe** (omega `fe56f0961ff7`, task `261126-lossy-markdown-parses`, stays open; fork `410947ca`, draft 22, unposted; `omega` pushed to the fork, fast-forward from `b39f244f`, old tip `omega-pre-gfm-table-rows`). The parser applied Pandoc's rule (a row needs a pipe) to GFM; cmark-gfm and markdown-it-py read `c` after `| b |` as a one-cell row. Engineer's numbers: fork tests 7249 passed; `scripts/check.sh` exit 0; of the real documents, GFM ones differing from the references fell from 87 to 82 with none new; of 4,200 generated inputs per flavor 712 now agree in GFM and none newly differs or fails to print back. The PM verified tips, the commit message and the push, not the numbers. Left over, not ranked: a table starting on a list marker's line (`- | a |`) is not read as a table, and a tab-indented line in a quote. Count: 4, so the next cycle is the parser fork maintenance cycle.

*PM, 2026-12-04 (line endings measured).*

**Mixed line endings are rare, and Ω's writes mishandle them in three small ways** (omega `9a127c691c4c`, task `261201-line-ending-dialects`, still inception; the survey is `tools/line_ending_survey.py`). Engineer's numbers: of 109 dogfood files none mix; of 39 corpus files 1 mixes (built on purpose); of 32 harvested documents 1; of 2,842 third-party files 0. They arise from foreign text embedded in a document. On a constructed mixed document, inserted lines take `\n` even in a CRLF section, split re-spells a kept CRLF line as LF, and a move adds its blank line as `\n`. The PM verified the commit and its contents, not the numbers. **For the user:** which rule gives added lines their ending (first line, majority, nearest preceding line, enclosing section); the engineer left it open, and a narrow fix for the split finding waits on it. Maintenance count: 3.

*PM, 2026-12-03, second cycle of that date (moves of tab-indented rST blocks).*

*Engineer, 2026-12-04: `261201-move-tab-indented-block-refused` is closed. Tab
marker-line indentation is read by column, and nest, unnest, enclose, dissolve,
split and merge retry like move; 0 of 84,000 generated tab/spaced pairs
refuse on the tab text alone. The paragraph below is the state at 3cd11fe.*

**A `move` of a block with tab-indented lines in rST now works** (omega
`3cd11fe005d9`; the task was still open then). On a
failed first try, `move` retries once with tabs expanded to the next multiple
of 8, and an opaque node is compared with tabs read at its own column. Engineer's
numbers, from a throwaway generator: of 4,908 moves, 251 refused before are
accepted now, none accepted before is refused now, and no accepted output
differs between builds. **Still refused:** 8 moves (about 0.2%) that accept on
the spaced text, all with a tab in a list item's own marker-line indentation;
next, read the prefix's columns, then close. The other writes using the same
dedent (`nest_item`, `unnest_item`, `enclose`, `dissolve`, `split`, `merge`)
don't retry yet. The PM verified the commit's contents and tips, not the
numbers. This leaves the parser misreadings below as the next candidates, with
the task's residual first. Maintenance count: 1.

*PM, 2026-12-03 (parser fork maintenance, count reset to 0).*

**The fork is rebased onto upstream `ce64d4e0`** (omega `b6453bbd2186`; fork
`omega` `b39f244f`, 12 commits, none dropped, no conflicts; old tip
`omega-pre-ce64d4e0` at `54ae68c9`; `omega` pushed to the fork with
`--force-with-lease`; the fork's `main` fast-forwarded). Upstream's 9 commits
changed nothing we read differently. Engineer's numbers: fork tests 7243
passed; `scripts/check.sh` 1027 passed, 147/147 exact, 41 page tests; of 9,867
real documents the summaries are byte-identical; of 2,025,227 generated inputs
per flavor no newly failing print back, panic or syntax-tree change. The PM
verified tips, messages and the push, not the numbers. **To check:** the
`Build and Test` run on the fork's `main` was still queued after about 12
minutes. The next focus is the older misreadings named below (indented code in
a quote read as a paragraph; a line at the outer item's column after a quote
holding a non-paragraph block). Maintenance count: 0.

*PM, 2026-12-03 (list inside a quote on a marker line).*

**`- > - > q`, `- > 1. > q` and `1. > - > q` now print back** (omega
`360997684e61`; fork `54ae68c9`, draft 21, unposted; `omega` pushed to the fork,
fast-forward from `4d46884b`, old tip `omega-pre-list-in-quote-marker-line`).
The cause had two parts: the in-quote branch dropped the inner item's dispatch
signal, and the dispatcher stripped only the innermost marker of the line (a
new opt-in flag makes it strip all of them, for that dispatch alone).
Engineer's numbers: fork tests 7232 passed; `scripts/check.sh` exit 0 (1027
passed outside it, 147/147 exact, 41 page tests); no real document changes in
9,595; of 53,760 generated inputs per flavor the only transition is lossy to
printing back (2,240 each). Trade: of the newly open CommonMark inputs 292
differ from cmark-gfm in structure, all from the two older causes named
below. The PM verified the commit message, tips, diff scan and push, not the
numbers. This was the last known silent container failure in the parser. Locked
examples in tests moved to `- - ` with a trailing space (dropped by
`add_list_item_with_nested_empty_list`), which is still locked and cheap to fix.
An idea of mine: next fix the two older misreadings (indented code in a quote
read as a paragraph; a line at the outer item's column after a quote holding a
non-paragraph block), since they now account for every measured structure
difference among these inputs. Maintenance count: 4, so the next cycle is the
parser fork maintenance cycle.

*PM, 2026-12-02, third cycle of that date (quote on a two-deep marker line).*

**The `- - > x` byte loss is fixed** (omega `6a3e1442754e`; fork `4d46884b`,
draft 20, unposted; `omega` pushed to the fork, fast-forward from `c3c0ec32`,
old tip `omega-pre-quote-on-nested-marker`). The inner item's signal that a
quote opened on the marker line was dropped; it is now passed on. Engineer's
numbers: fork tests 7228 passed; `scripts/check.sh` exit 0; no real document
changes in 9,587; of 156,360 generated documents the only transition is lossy
to printing back (15,300 CommonMark). Trade: of those newly open inputs 6,372
differ from cmark-gfm in structure, from two older causes (indented code in a
quote read as a paragraph; a line at the outer item's column after a quote
holding a heading, break, HTML block or fence stays in the inner item), none
in real documents. The PM verified the commit message, tips and push, not the
numbers. **Still open and silent:** a list inside a quote on a marker line
(`- > - > q`, `- > 1. > q`) still fails to print back (the dispatcher strips
only the innermost marker; the engineer's trial made it worse and reverted
it); it is the still-locked example in tests. An idea of mine: next fix the
two older misreading causes, since they now account for most generated
differences. Maintenance count: 3.

*PM, 2026-12-02, second cycle of that date (HTML block in a quote in a deep list).*

**`261130-carried-text-in-containers` is closed** (`beba1a3bd6e2`). The parser
fork read an HTML block in a quote as one line when the enclosing list item's
content column was four or more (`10.` markers, or two lists deep), so a
correct carrier came back misread. The fix is fork commit `c3c0ec32`
(draft 19, unposted); `omega` is now `c3c0ec32` and was pushed to the fork
(fast-forward from `64f9c376`, old tip `omega-pre-html-in-indented-quote`).
The entries below that call the two-deep quote an open failure are history.
Engineer's numbers: fork tests 7224 passed; `scripts/check.sh` 1025 passed,
145/145 exact; no real document changes in about 10,780 parsed in three
flavors; of 2,982 generated documents 576 now match cmark-gfm's structure and
none newly differ. The PM verified the commit message and tips, not the
numbers. Still open and silent: a quote on the marker line of a two-deep list
(`- - > x`) drops bytes in the parser tree (`261126-lossy-markdown-parses`), and
12 generated inputs where an indented line after a blank in such a quote reads
as a paragraph where cmark-gfm reads code. An idea of mine: take the
`- - > x` loss next, since it is the last known silent container failure.
Maintenance count: 2.

*PM, 2026-12-02 (the parser fork trial landed).*

The user decided the direction: forward, fixing regressions as they appear,
not holding `omega` on old upstream versions (recorded in the maintenance
template and `261013-panache-local-fixes`). **`omega` is now `64f9c376`**, nine
commits on upstream `248a132d` (old tip `omega-pre-248a132d`), pushed to the
fork. The fork's tests (7219) and Ω's `scripts/check.sh` pass. The entry
below that says landing waits on the user is answered. The user also decided
that whitespace-only end lines of code are dropped by default through rST
(`261130-rst-code-text-lost`).

*Engineer cycle, 2026-12-02 (code text lost through rST, third slice).*

Built on the user's tentative decision of 2026-12-01 (`261130-rst-code-text-lost`,
stays open): whitespace at the end of a line is kept in the `.. code::`
directive and counted in `omega-trail-N`; code of whitespace alone, an empty
block included, travels in the md block carrier `CODE_BLOCK` holding the
Markdown fence (language too, when it is one word). Across 4,500 generated
documents Ω's code was exact at both stages and docutils gave no message. Still
lost: the whitespace of a line of whitespace alone at the very start or end of
the code (Ω's directive text ends at its last line with text), form feeds,
and line-boundary characters. For the user: the options for those ends are in
the task ("Third slice"). An idea of mine: leave the end lines as a named
loss once loss codes exist, since a carrier would hide real code for a
trailing blank.

*PM cycle, 2026-12-01, third of that date (parser fork maintenance).*

**Fork maintenance ran; the count is 0.** Upstream is unchanged at `248a132d`.
The engineer traced the 27 Pandoc print-back regressions to a tab before a
quote marker past a list item's content column (older than upstream's commit),
and fixed it on the trial branch (`omega-rebase-248a132d`, now `64f9c376`,
local). `omega` did not move, nothing was pushed. Landing waits on the user
(run record `tasks/recurring/runs/261201-panache-fork-maintenance.md`): 730
Pandoc readings newly match `pandoc`, 54 newly differ, 13 fenced-div readings
change, no real document changes. An idea of mine: land it, since the cost that
locked a whole document is gone. After that, silent changes across formats
still come first, starting with the parser fix for
`261130-carried-text-in-containers`.

*Earlier, PM cycle, 2026-12-01, closing notes (the user's answers, and kept tabs).*

The user answered the open questions on 2026-12-01:

- **Kept tabs: decided.** A tab stays in a block's raw text only where the
  block's column agrees, modulo 8, with the column the rST view writes. It is
  built (`9d0e9b03`; `261201-rst-tab-width-after-respelling`, closed). Across
  two sets of 12,000 generated documents, none that came back exactly or in
  docutils' reading before fails now, and every document that still changes
  also changes when written with spaces. The cost: a `move` of a block with a
  tab to the top of a document is refused about 1% more often (84 of 43,783
  writes), in 70 of those 84 where the old result read differently from the
  spaced one. Inline nodes with tabs and blocks inside a larger kept block
  weren't covered. The PM reran `scripts/check.sh` in the sandbox: 1021
  passed, 0 failed, 4 ignored, 141/141 exact, then Chrome didn't start; the
  engineer's page test outside the sandbox passed 41. The PM didn't rerun the
  old-and-new comparisons.
- **Code text lost through rST: go ahead (tentatively decided).** The user said
  to go for it on the engineer's recommendations: trailing whitespace is kept in
  the `.. code::` directive and counted in a class, as tabs are; a block of
  whitespace alone uses the block carrier holding the Markdown fence (Q12). The
  README is to be updated to match as each lands. Next work.
- **Refusals are undesirable and transitional.** See the refusals backlog below.
- **The parser rebase** answered itself on schedule: the next cycle is the
  maintenance cycle, which rebases onto current upstream again.
- **Line endings** are mostly spelling, not meaning, and may be local to a
  section. `261201-line-ending-dialects` opens with an experiment first, and the
  larger look comes with styles.
- **Upstream drafts 11 to 17** stay unposted a while longer.
- **README** is kept in step with policy and implementation, and truthful about
  what holds today.

*Earlier, PM cycle, 2026-12-01, second of that date (tab-indented rST blocks).*

This cycle fixed the failure the last one recommended
(`261201-rst-tab-indent-in-containers`, closed; `e8421054`). A tab that began
in a container's indentation and reached past an rST block's column was removed
whole, so the block could come back from Markdown meaning something else. Such
a line now keeps its columns, written as spaces (**proposed**; README, "Tabs
in the indentation of an rST block"). The task is closed for that tab alone.
Two things are open:

- **Newly refused moves** (`261201-move-tab-indented-block-refused`; see the
  refusals backlog). The write
  check could not see these tab lines before. Now it refuses moves it used to
  accept: 36 in the engineer's generated writes, of which 31 work on the spaced
  text (in 14 of those 31 the old result had changed no block's text, by the
  engineer's throwaway comparison). The refusal is reported to the caller.
- **Kept tabs change width** where the rST view puts a block at another column,
  silently, as before (`261201-rst-tab-width-after-respelling`; fixed later
  that day, see above).

The engineer also reports one generated input in 12,000, a malformed `math`
directive, that the old build kept and the new one doesn't; its new output
matches the old build's for the spaced text.

Silent failures known and open: trailing whitespace and whitespace-only blocks
in code (`261130-rst-code-text-lost`, waiting on the user), kept tabs (above),
and carriers or quotes that the parser fork misreads
(`261130-carried-text-in-containers`). The PM found that the last reaches
further than recorded: a carrier in a quote one list deep, after a `10.`
marker, also fails to come back. An idea of mine: after maintenance, take the
parser fix for that task, since it needs no spelling choice; landing it may
need the user if it brings new parser failures.

The PM reran `scripts/check.sh` in the sandbox (local pre-flight hook skipped):
1017 passed, 0 failed, 4 ignored and 141/141 round trips exact, with the rST
oracle self-test passing, then it stopped when Chrome didn't start. The
engineer's page test outside the sandbox passed 41. The PM compared docutils'
readings before and after a trip for the reported case and 3,000 generated
documents (empty comments and system messages ignored): the reported case
matches, and all 109 differences also occur with the tabs written as spaces.
The PM reproduced one refused move. The PM didn't rerun the before-fix test
failures, the engineer's old-and-new comparisons or write comparisons.
`omega` in the fork didn't move, so nothing was pushed. Maintenance count: 4.

*Earlier, PM cycle, 2026-12-01 (tabs and blank end lines in code).*

**Silent changes across formats still come first.** This cycle fixed part of
`261130-rst-code-text-lost` (`c5a9d63e`; the task stays open). Tabs, and blank
lines at either end of a code block, now survive Markdown → rST → Markdown. The
rST view keeps tab characters inside `.. code::` and counts them in a class
name. The spelling is **proposed** (README, "Tabs and blank lines at the ends
of code in rST"). Its costs: an rST author who adds or removes a tab has to
change the count; a tool that converts the tabs leaves a directive that Ω no
longer reads as code, with nothing reporting it (a Markdown view then carries
the directive in a comment); and in some containers docutils shows a first tab
narrower than four spaces, as it can for any rST at that column.

Three silent failures are known and open. The README's status list names the
first two:

1. **Trailing whitespace in code, and code blocks of whitespace alone**
   (`261130-rst-code-text-lost`). Both wait on the user (below).
2. **A block quote two or more lists deep** is misread by the parser fork
   (`261130-carried-text-in-containers`).
3. **A tab-indented opaque rST block in a list item** can change meaning
   through Markdown (`261201-rst-tab-indent-in-containers`, new; found with the
   older build too). An idea of mine: take this next, since it needs no new
   spelling and no product choice.

The task also records that U+0085 and U+2028 in code are read differently by
docutils.

The PM reran `scripts/check.sh` in the sandbox (local pre-flight hook skipped):
1012 passed, 0 failed, 4 ignored and 139/139 round trips exact, with the rST
oracle self-test passing, then it stopped when Chrome didn't start. The
engineer's page test outside the sandbox passed 41. In the PM's own generated
inputs, the 4,792 whose code the Markdown parser read as written (of 7,500,
without trailing whitespace) came back from rST with the same semantic tree,
source positions aside. On a made-up guide, docutils showed the code with tabs
expanded and no messages. Hand-edited near-misses came back exactly. The PM
didn't rerun the before-fix test failures, the engineer's docutils comparisons
or the block view checks. `omega` in the fork didn't move, so nothing was
pushed. Maintenance count: 3.

*Earlier, PM cycle, 2026-11-30 (code with shared indentation).*

**Silent changes across formats still come first.** This cycle fixed the
failure the last one recommended (`261130-rst-literal-shared-indent`, closed;
`c0bcbee7`, `77843efc`). A code block whose non-blank lines all begin with a
space now keeps that indentation through rST. The rST view writes it as
`.. code::` with `:class: omega-code`, which docutils shows with the
indentation intact. The spelling is **proposed**. Its cost: a hand-written
directive with exactly that text is now read as a code block. In the PM's
review, the first version also read near-matches that way, so a hand-written
one with no shared indentation came back as `::`; `77843efc` leaves such
directives opaque. Two silent failures are known and open, and the README names
them:

1. **Other code text lost through rST** (`261130-rst-code-text-lost`, new):
   tabs, trailing spaces, blank lines at the ends of code, and empty code
   blocks, which disappear. An idea of mine: measure the candidate spellings
   next, starting with tabs, because Makefile and Go code depends on them
   (how often real documents have them is not measured). The choice may need
   the user, since the known block carrier would hide the code from rST readers
   (Q7, Q12).
2. **A block quote two or more lists deep** is misread by the parser fork, so a
   carrier there doesn't come back (`261130-carried-text-in-containers`). The
   fix is in `../panache-omega`; if it brings new failures, landing it is the
   user's call.

The engineer also reports, with no task, an indented code block after a list
item's paragraph that the parser reads as a nested list when its first line
looks like a list marker (not checked against cmark by anyone). The PM
reproduced the original input and the review's input round-tripping byte for
byte, had docutils 0.23 read two nested blocks intact with no messages, and
reran `scripts/check.sh` in the sandbox (local pre-flight hook skipped): 1006
passed, 0 failed, 4 ignored and 138/138 round trips exact, with the rST oracle
self-test passing, then it stopped when Chrome didn't start. The engineer's
page test outside the sandbox passed 41. The PM didn't rerun the before-fix
test failures or the engineer's generated-input checks. `omega` in the fork
didn't move, so nothing was pushed. Maintenance count: 2.

*Earlier on 2026-11-30 (carried text in containers; its first open failure is
the one fixed above).*

**Silent changes across formats come first.** `F → Ω → G → Ω → F = id` is the
decided law, and `omega view` doesn't check its output, so a failure there
reaches an operator with nothing reported. This cycle fixed one
(`261130-carried-text-in-containers`, `444c402b`): in a block quote, a
construct carried across formats lost its own indentation, which could move a
directive's options or body out of the directive. No corpus or project
document had the shape. Two failures are known and open, and the README now
names them. Both are candidates for the next cycles:

1. **A Markdown code block whose lines are all indented** loses the shared
   indentation through rST, at top level too
   (`261130-rst-literal-shared-indent`, new). An idea of mine: take this next,
   since it changes code text in the simplest place. Its first step is to
   measure what docutils reads for each candidate spelling; if all of them need
   new carrier syntax, the design may need the user (Q12).
2. **A block quote two or more lists deep** is misread by the parser fork, so a
   carrier there doesn't come back. The task stays open for it. The fix is in
   `../panache-omega`, which was outside this cycle's write scope; if a fix
   brings new failures, landing it is the user's call.

The engineer's report and the task list further smaller defects; they have no
tasks of their own. The PM reproduced the two original inputs fixed and both
open failures, and reran `scripts/check.sh` in the sandbox (local pre-flight
hook skipped): 999 passed, 0 failed, 4 ignored and 136/136 round trips exact,
with the rST oracle self-test passing, then it stopped when Chrome didn't
start. The engineer's page test outside the sandbox passed 41. The PM didn't
rerun the before-fix test failures or the engineer's throwaway surveys.
`omega` in the fork didn't move, so nothing was pushed. Maintenance count: 1.

*Earlier on 2026-11-30 (parser fork maintenance).*

*PM cycle, 2026-11-30 (parser fork maintenance).*

**The rebase onto upstream `248a132d` is parked, waiting on the user**
(`261013-panache-local-fixes`;
`tasks/recurring/runs/261130-panache-fork-maintenance.md`). Upstream is one
Pandoc fix past `v3.20.0`, and all eight local patches are still needed. The
rebase (local branch `omega-rebase-248a132d`) passes the engineer's checks, and
none of 9,889 real documents changes in any probe result or syntax tree. Of
788,387 generated inputs, CommonMark and GFM trees don't change; in Pandoc, 27
stop printing back (upstream alone does the same to them), 54 are newly read
differently from `pandoc`, and 730 newly match it. Under the maintenance rule
that trade-off is the user's, so `omega` stays at `8e291dcc` and Ω builds what
it built before. **proposed** (the engineer's idea, and the PM agrees): wait
for the next maintenance cycle, because no measured real document gains from
landing, while the commonest new failure locks a whole document in Pandoc.

The PM checked that the branch tips match the report and that the regenerated
patches of drafts 11 to 17, applied to `248a132d`, rebuild the trial's tree. The
PM didn't rerun the fork's tests, the document comparison or the generated
inputs. The fork's `main` was fast-forwarded to `248a132d` on GitHub; `omega`
had nothing to push. Both workflows that push started on the fork passed. On
the final records, the PM's `scripts/check.sh` in the sandbox (local pre-flight
hook skipped) gave 995 passed, 0 failed, 4 ignored and 135/135 round trips
exact, with the rST oracle self-test passing, then stopped when Chrome didn't
start; the engineer's page test outside the sandbox passed 41.

The maintenance run set the count to 0.

*PM cycle, 2026-11-29 (writes through a foreign view).*

**Writes through a foreign view have a first slice**
(`261129-foreign-view-writes`; its choices are **proposed**). Blocks of a
Markdown file can be replaced or inserted with rST, and the reverse, by session
ID (`omega get`, `put`, `put-insert`; they print the result and change no
file). It was chosen because PutGet is a v0 law that had no task, while the
code for stage 1 styles waits on a review. PutGet holds by meaning for the
accepted writes the tests check. It holds byte for byte only for content
already in the view's own spelling. The user decided on 2026-11-30 that meaning
is enough for other content, and the README's law now says so. A rewritten block also loses its
old spelling, apart from the bullet, list tightness and `::`. Sections,
headings, list items and saving a whole edited view are not covered. In the
PM's review, mistyped rST was being stored in the Markdown file as carrier
links; it is now refused (`d3c4ac6d`), for the errors `omega-rst` detects.
The task lists input docutils warns about that is still accepted. The PM reran
`scripts/check.sh` in the sandbox before that fix (993 passed, 0 failed, 4
ignored; it stopped when Chrome didn't start), and after it the 16 `putget`
tests and the refusal on a throwaway file. For the fix, the engineer reports
995 passed, 0 failed, 4 ignored and, outside the sandbox, 41 page tests.

Also open, and not taken this cycle: reordering sibling sections can rewrite a
skipped heading level (`261016-section-moves`, Current Reality).

**Earlier on 2026-11-29** (the stage 1 styles cycle and the decision that
followed):

1. **The marker-line indented code fix is landed** (`261126-lossy-markdown-parses`;
   decided by the user, 2026-11-29). The fork's `omega` is at `8e291dcc` (old tip
   `omega-pre-marker-code`). On landing, `scripts/check.sh` passed outside the
   sandbox (949 passed, 0 failed, 4 ignored, 41 page tests), as did the fork's
   tests (7213 passed, 0 failed, 10 ignored), check, Clippy and format. In
   `md_parse_check.py run` no real document shows the misreading; 3 differ in
   CommonMark structure and 6 in GFM, higher by one each than the day before's
   comparison on an older snapshot (the PM reread every differing document with
   the old and new code; the increases don't come from the fix). The cost measured the day before on 288,770
   generated inputs stands and wasn't rerun: 77 CommonMark and 393 GFM newly fail
   to print back, 15 GFM newly panic, 12 in each flavor lose a right block
   structure, some right code values become wrong, and some newly accepted moves
   are read differently by the references. The older defects it exposes are open.
2. **The faults in review findings 5 and 6 are fixed** (`261126-toas-omega-review`,
   `1bff9170`; finding 6 on Unix). Send through a block now gives the start of
   the next line that has text, and ordinary termination of the server stops a
   run that is still going (that behaviour is proposed). Inside a list or quote,
   a result inserted at the offset can still change the blocks around it; where
   it should go there is not decided, and the task lists the options. The task
   stays open for that, for the proposed behaviour and for the hand test in a
   browser. The PM reran `scripts/check.sh` in the sandbox, with the local
   pre-flight hook skipped because it puts cargo's target directory where the
   sandbox can't write: 941 passed, 0 failed, 4 ignored, 128/128 round trips
   exact, then Chrome failed to start. The engineer ran the page test by itself
   outside the sandbox (41 passed). The PM also tried both fixes on a real
   server and saw the list case break up as documented.
3. **Writes now copy the document's spelling** (`261129-stage-1-styles`; the
   rule was decided by the user, 2026-11-29, and amends Q5). Enclosing as a
   list takes the document's bullet, and new or releveled Markdown headings
   take its ATX or setext form, where it uses one consistently; otherwise `-`
   and ATX. How "consistently" is read is proposed. `omega spellings` shows
   what a document uses. Its first version was quadratic or worse (12.8 s on the
   README in a debug build, 0.22 s after the fix); the PM's review had missed
   it. Checks: 977 tests passed (0 failed, 4 ignored) before a layout-only fix
   to one test file, then format, Clippy, 129/129 round trips and the oracle
   self-test passed; 41 page tests passed outside the sandbox.
4. **Style config drafts await the user's review** (slice 3, asked for by the
   user): a schema and hash rule in the README, and community-based configs
   with samples in `docs/styles/drafts/`. Nothing reads them yet.

**The parser fork is on upstream `v3.20.0`**, by the user's decision on
2026-11-28 (tip then `3a2ae217`; the old tip is `omega-pre-320`). The six local
fixes it carried over were all still needed. `scripts/check.sh` passes (931 passed, 0 failed, 4 ignored, 41 page
tests), as do the fork's tests (7211 passed, 0 failed, 10 ignored). Documents
differing in structure from both references fell from 17 to 14 in CommonMark and
from 20 to 17 in GFM. Generated inputs weren't compared across the rebase, so
the generated-input figures below describe the `v3.18.0` stack. Fork maintenance
now recurs about every fifth scheduled cycle
(`tasks/recurring/templates/panache-fork-maintenance.md`, which keeps the count).

**The quote-line misreading is fixed for most shapes** (`3a2ae217` since the
rebase, first `c878492f`; the old tip then was `omega-pre-quote-item`). The user decided on
2026-11-28 to land it. In CommonMark and GFM, a `>` line short of a list item's
content column had stayed in a quote inside the item, so deleting that quote
also removed the later text. On the engineer's 366,848 generated inputs, those
with the shape fell from 125,331 to 897 in CommonMark and from 124,491 to 1,031
in GFM. The cost on the same inputs: 219 CommonMark and 2,694 GFM newly fail to
print back (they open locked), and each flavor gains one panic (the whole file
locks) and one newly misread input that nothing flags. After landing, the PM
reran `scripts/check.sh` (exit 0, 931 passed, 0 failed, 4 ignored, 41 page
tests), the fork's tests (7053 passed, 0 failed, 10 ignored), check, Clippy and
format, and `md_parse_check.py run` in release and debug (CommonMark 17, GFM 20,
Pandoc 38 differing, as before the fix). The PM did not rerun the generated
comparison.

**The unclosed fence in a list item is fixed** in the local fork (`418a80d5` since
the rebase, first `6946a5a4`; the old tip then was `omega-pre-list-fence`). On one set of 8,367 real
documents, the engineer measured those differing in structure from both
references falling from 30 to 13 in CommonMark and from 33 to 16 in GFM, with
no document newly differing, failing to print back, locking or panicking, and no
Pandoc result changing. The PM reran `scripts/check.sh` (exit 0, 929 passed, 0
failed, 4 ignored) but not that measurement or the fork's own tests.

The fix has a cost on generated inputs (engineer's run, 323,706 of them): 2,394
in CommonMark and 2,868 in GFM newly fail to print back, and 6 GFM ones newly
panic. The engineer traced each to the old parser failing on a related input.
The PM tried one print-back failure, which opens with a locked block, and the
shortest older form of the panic, which a release build also opens locked. The
other cases weren't tried by the PM. The task records its "no generated input
newly fails" box as not met. The user decided on 2026-11-28 to keep the fix.

Earlier measurement, 2026-11-27 (`tools/md_parse_check.py`): none of the
container shapes the task had listed occurs in real documents. A second
misreading was fixed that day (`2a779910`): a list item after a quote was read
as part of the quote. The comparison covers blocks only, and nothing outside the
transcript stores and this repository has been read.

Done on 2026-11-27, the later items at the user's request:
- **Locked blocks are built** (`261126-locked-blocks`, closed). Slice 4: the
  block view marks, explains and edits a lock. Slice 3: an rST view shows a
  lock's Markdown as a literal block, and the Markdown view of it has the same
  bytes. `scripts/check.sh` after slice 3: exit 0, 925 passed, 0 failed, 4
  ignored; 41 page tests.
- **CRLF line endings** (`261127-text-pane-crlf`,
  `261127-crlf-structural-writes`). Documents with mixed endings still get LF
  on lines a structured write adds.

Only headless Chrome has run the page.

Writes can still go wrong where a lock ends too early (an HTML comment or code
fence left open across a blank line) or where a parse prints back and misreads
the text, such as the remaining shapes of the quote line. Such a lock can now be moved or deleted,
apart from the text that belongs with it. The advice to use a copy or version
control stands.

Landed 2026-11-26: the `toas-omega` block-view and core work (Send, Cancel,
following the file, adding blocks, `insert_section`, math), with fixes for four
review findings: other sites' requests, script in the preview, Cancel stopping a
later run, and a conflict with no way out. They weren't tried by hand in the
built-in browser. Two smaller findings stay open (`261126-toas-omega-review`:
Send through a block can point inside the next block's indentation, and a run
outlives the server).

Done earlier on 2026-11-26: a fence quoted in a list item prints back
(`261126-fence-in-quoted-list-item`; PM reran `scripts/check.sh` and the
Markdown round trips).

**Waiting on the user:**

- **Answered since 2026-12-08:** the rule for added lines' endings (tentatively,
  2026-12-13) and the review of the style config drafts (accepted 2026-12-16).
- **Refusals backlog** (the user, 2026-12-01: refusals are undesirable, and
  should be transitional; keep a backlog and work through it as things become
  clear or unblocked). Entries:
  - moves of tab-indented blocks refused by the write check
    (`261201-move-tab-indented-block-refused`; the engineer suggests comparing
    raw text with tabs read at the new column);
  - the writes the foreign view refuses (`261129-foreign-view-writes`, Open
    Fronts; 11 CRLF refusals await the line-ending work in
    `261201-line-ending-dialects`);
  - rST that `put` refuses, and accepted input docutils warns about (same
    task);
  - a whitespace-only code block and trailing whitespace, until the spellings
    above land.
- **Foreign-view writes** (`261129-foreign-view-writes`, Open Fronts; what
  PutGet promises was decided on 2026-11-30: meaning is enough for content not
  in the view's own spelling): whether line endings inside carried text (11
  CRLF refusals) and list tightness count as meaning. The slice's other rules,
  including how an existing mistake may be kept, are unreviewed.
- **Send inside a list or quote** (`261126-toas-omega-review`, Open Fronts):
  where the result should go, with the related question for an rST paragraph
  ending in `::`.
- **Drafts 16 and 17** (`docs/upstream/panache/`) are the user's to post or
  not. Their commits are on the fork's `omega` branch.
- **Draft 15** (`docs/upstream/panache/`) is the user's to post or not. Its
  commit now sits on upstream `v3.20.0` in the local fork.
- **Draft 14** (`docs/upstream/panache/`) is the user's to post or not. Its
  commit now sits on upstream `v3.20.0` in the local fork, and the engineer
  suggests fixing the older defects it exposes first.
- **Slice 3 proposals** (README "Locked blocks in rST"): what the marker
  records, and that a damaged pair is read as ordinary rST with nothing
  reporting it, are unreviewed. (The user accepted on 2026-11-27 that editing
  the visible block edits the Markdown.)
- **Line-ending proposals** (README "Line endings") are unreviewed.
- **Slice 4 proposals** (README "Cause codes" and "Locked blocks in the page")
  are unreviewed: five `lock-` codes, a notice before delete in place of a
  dialog, and a copied report that includes the locked text. The code set stays
  questioned.
- **How far a lock reaches** (closed `261126-locked-blocks`, Open Fronts). The engineer
  saw typing `- - > ` before one paragraph between two lists lock 14 lines, and
  a short file ending in a failing shape lock whole (cause not analyzed). No
  rule was changed.
- **Slice 2 proposals** (README, "Writes around a lock") are unreviewed.
  Whether `enclose_section` may take in a lock is open.
- **Decided rules with effects that may surprise** (no change made): two locks
  can't become neighbors, so the only open block between them can't be moved or
  deleted; and a large lock is deleted whole.
- **Long loose lists** (closed `261126-locked-blocks`, Open Fronts). The decided
  list-item edge rule locks a whole long loose list when any part of it fails.
  Nothing waits on this. (Blocks after a locked heading staying in the previous
  section was allowed by the user on 2026-11-26.)
- **Upstream drafts 11 to 13** (`docs/upstream/panache/`) are the user's to
  post or not. Upstream `v3.20.0` alone still fails `omega-md`'s tests for
  them.
- **A wider measurement** (optional): running the same comparison over other
  Markdown on this machine would show whether the rates hold outside agent
  conversations. It means reading more of the user's files, so it has not been
  done.
- **README "Block view"** is still proposed (`261014-block-view-readme`).

## 0. Focus Queue

<!-- WORKBOARD:NOW:START -->
- **[`261011-omega-requirements`]** `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c...
- **[`261011-spatial-world-view`]** Capture the original idea that led to Ω: a Godot world that projects the user's working collection, where items can be progressed. It's parked until Ω... ⚠️ Stale
- **[`261011-style-scope-policy`]** Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document. ⚠️ Stale
- **[`261013-panache-local-fixes`]** One local branch per bug, based on upstream `main`, each passing Panache's full validation command and containing: a golden parser fixture (and snapsh...
- **[`261014-block-view-readme`]** A README section "Block view" (labelled *Proposed* until the user accepts it) that settles: **which nodes are blocks** and how inline content is shown... ⚠️ Stale
- **[`261015-operation-spelling-style`]** A written node follows the document's style when it has one: its selector decides the bullet character, heading form, emphasis marker and so on; when ...
- **[`261016-section-moves`]** A way to move a whole section so that the caller says its relation to the new neighbours (sibling, child, or the parent of a range) and not a level, w...
- **[`261018-block-view-skeleton`]** A crate (`crates/omega-block-view`, first a spike under `spikes/block-view`) that opens a `.md` or `.rst` file and serves a page showing the blocks as... ⚠️ Stale
- **[`261101-math-expressions`]** An expression node with an AST over a small grammar (sums, products, powers, fractions, roots, sub/superscripts, functions, relations, composition). N... ⚠️ Stale
- **[`261108-harvest-conversation-examples`]** A local tool (`tools/harvest.py`, standard library only) that reads the three formats into one stream of messages (source, session, role, kind, text),... ⚠️ Stale
- **[`261126-lossy-markdown-parses`]** No Markdown input loses or reorders bytes, and none that does can reach a write.
- **[`261126-toas-omega-review`]** The block view acts only on requests from its own page, a document's text can't run script there, and the other findings are fixed or accepted by the ...
- **[`261129-foreign-view-writes`]** A caller can replace a block, named by session ID, with new content spelled   in the other format, and insert such content. The write is accepted only...
- **[`261129-stage-1-styles`]** A document's trivia is a selector naming a pinned style, plus a residual. Stage 0's laws still pass with the CST no longer serving as the stored trivi...
- **[`261129-test-run-time`]** Test run time
- **[`261130-rst-code-text-lost`]** The code's text survives the round trip byte for byte, or the view refuses or names the loss.
- **[`261204-spec-examples-as-oracle`]** Every example's input round trips through `omega-md`, and is a case for `md_parse_check.py`, without the text being committed to the MIT tree unless t...
- **[`261205-rst-view-silent-meaning-changes`]** Each cause below is either fixed (an escape hatch carries it), or reported with a loss code, or listed as a known mismatch with its reason, as the cor...
- **[`261209-pandoc-list-boundaries-in-parser`]** The parser's list boundaries and first markers agree with `pandoc` for fancy lists, or the difference is recorded as a deliberate one.
- **[`261212-docutils-oracle-refresh`]** A monthly refresh (user, 2026-12-12), defined in `tasks/recurring/templates/docutils-oracle-refresh.md`, with the first run done.
- **[`261214-save-whole-edited-view`]** A command and a `Session` operation that take the document and the edited whole view text, align the view's blocks old against edited, and apply `put`...
- **[`261218-asciidoc-third-format`]** The README states AsciiDoc's place in Ω: mismatch-matrix rows against Markdown and rST, escape-hatch encodings, loss codes (`adoc/...`) and open quest...
- **[`261221-egress-audit-gate`]** No push happens without that examination. The user's words: "I don't want pushing to be more automatic than checking if what we're pushing is appropri...
- **[`261221-replace-refuses-own-text`]** The text `show` prints can be edited and written back wherever the edit means what it says in place.
- **[`261222-edit-journal`]** Either a journal with a stated need, or a recorded decision that commits plus session undo are enough.
- **[`261223-attributes-and-escapes-still-unread`]** Each of the above is read as the format's reference reader reads it, and held or reported.
- **[`261226-names-that-lead-into-the-document`]** In a Markdown view such a link is a working link with readable text, and the document comes back the same.
- **[`261227-server-end-tests-hang`]** A server that doesn't end fails its test with a message that says so, within a bounded time, and leaves no process behind.
<!-- WORKBOARD:NOW:END -->

## 1. Relationship Tree

<!-- WORKBOARD:RELATIONSHIP_ROOTS:START -->
`261011-omega-requirements`
<!-- WORKBOARD:RELATIONSHIP_ROOTS:END -->

<!-- WORKBOARD:RELATIONSHIP_TREE:START -->
- `261011-omega-requirements`: `README.md` states the Ω contract well enough that follow-on tasks can each close one gap with a clear test story: the three layers (semantic union, c... (related `261012-omega-core-stage-0`, `261011-evaluate-panache-markdown-front-end`, `261011-choose-rst-concrete-syntax-parser`, `261011-spatial-world-view`, `261011-style-scope-policy`)
  - `261011-style-scope-policy`: Work out how style selectors at different scopes combine into one effective style per document. It's parked: v0 uses one selector per document.
  - `261013-panache-local-fixes`: One local branch per bug, based on upstream `main`, each passing Panache's full validation command and containing: a golden parser fixture (and snapsh... (related `261012-cross-format-projection`, `261011-evaluate-panache-markdown-front-end`)
  - `261014-block-view-readme`: A README section "Block view" (labelled *Proposed* until the user accepts it) that settles: **which nodes are blocks** and how inline content is shown... (depends on `261014-structured-operations`; related `261014-structured-operations`, `261015-operation-spelling-style`, `261011-spatial-world-view`)
  - `261015-operation-spelling-style`: A written node follows the document's style when it has one: its selector decides the bullet character, heading form, emphasis marker and so on; when ... (depends on `261014-structured-operations`, `261129-stage-1-styles`; related `261011-style-scope-policy`, `261014-block-view-readme`)
  - `261016-section-moves`: A way to move a whole section so that the caller says its relation to the new neighbours (sibling, child, or the parent of a range) and not a level, w... (depends on `261014-structured-operations`; related `261014-block-view-readme`, `261015-operation-spelling-style`)
  - `261018-block-view-skeleton`: A crate (`crates/omega-block-view`, first a spike under `spikes/block-view`) that opens a `.md` or `.rst` file and serves a page showing the blocks as... (depends on `261014-structured-operations`; related `261014-block-view-readme`, `261016-section-moves`, `261011-spatial-world-view`)
  - `261101-math-expressions`: An expression node with an AST over a small grammar (sums, products, powers, fractions, roots, sub/superscripts, functions, relations, composition). N... (related `261018-block-view-skeleton`, `261015-operation-spelling-style`, `261011-style-scope-policy`)
  - `261108-harvest-conversation-examples`: A local tool (`tools/harvest.py`, standard library only) that reads the three formats into one stream of messages (source, session, role, kind, text),... (related `261101-math-expressions`)
  - `261126-lossy-markdown-parses`: No Markdown input loses or reorders bytes, and none that does can reach a write. (related `261126-fence-in-quoted-list-item`, `261013-panache-local-fixes`, `261018-block-view-skeleton`, `261108-harvest-conversation-examples`)
  - `261126-toas-omega-review`: The block view acts only on requests from its own page, a document's text can't run script there, and the other findings are fixed or accepted by the ... (related `261018-block-view-skeleton`, `261126-locked-blocks`)
  - `261129-foreign-view-writes`: A caller can replace a block, named by session ID, with new content spelled   in the other format, and insert such content. The write is accepted only... (depends on `261012-cross-format-projection`, `261014-structured-operations`; related `261129-stage-1-styles`, `261015-operation-spelling-style`)
  - `261129-stage-1-styles`: A document's trivia is a selector naming a pinned style, plus a residual. Stage 0's laws still pass with the CST no longer serving as the stored trivi... (depends on `261012-omega-core-stage-0`; blocks `261015-operation-spelling-style`; related `261011-style-scope-policy`, `261011-evaluate-panache-markdown-front-end`)
  - `261130-rst-code-text-lost`: The code's text survives the round trip byte for byte, or the view refuses or names the loss. (depends on `261012-cross-format-projection`; related `261130-rst-literal-shared-indent`, `261201-rst-tab-indent-in-containers`)
  - `261204-spec-examples-as-oracle`: Every example's input round trips through `omega-md`, and is a case for `md_parse_check.py`, without the text being committed to the MIT tree unless t... (related `261205-rst-view-silent-meaning-changes`, `261126-lossy-markdown-parses`, `261129-stage-1-styles`, `261013-panache-local-fixes`, `261108-harvest-conversation-examples`)
  - `261205-rst-view-silent-meaning-changes`: Each cause below is either fixed (an escape hatch carries it), or reported with a loss code, or listed as a known mismatch with its reason, as the cor... (depends on `261012-cross-format-projection`; related `261204-spec-examples-as-oracle`, `261129-foreign-view-writes`, `261130-rst-code-text-lost`, `261126-lossy-markdown-parses`)
  - `261209-pandoc-list-boundaries-in-parser`: The parser's list boundaries and first markers agree with `pandoc` for fancy lists, or the difference is recorded as a deliberate one. (related `261208-pandoc-fancy-lists-read-as-bullets`)
  - `261214-save-whole-edited-view`: A command and a `Session` operation that take the document and the edited whole view text, align the view's blocks old against edited, and apply `put`... (related `261129-foreign-view-writes`)
  - `261218-asciidoc-third-format`: The README states AsciiDoc's place in Ω: mismatch-matrix rows against Markdown and rST, escape-hatch encodings, loss codes (`adoc/...`) and open quest... (related `261218-choose-asciidoc-parser`, `261220-omega-adoc-stage-0`, `261220-omega-adoc-sem`, `261221-adoc-inline-structure`, `261225-view-asciidoc`, `261226-definition-lists`, `261011-omega-rst-parser`, `261011-choose-rst-concrete-syntax-parser`)
  - `261221-egress-audit-gate`: No push happens without that examination. The user's words: "I don't want pushing to be more automatic than checking if what we're pushing is appropri... (depends on `261221-pin-parser-forks`)
  - `261221-replace-refuses-own-text`: The text `show` prints can be edited and written back wherever the edit means what it says in place. (related `261221-cli-read-one-block`, `261215-cli-replace-own-format`)
  - `261222-edit-journal`: Either a journal with a stated need, or a recorded decision that commits plus session undo are enough.
  - `261223-attributes-and-escapes-still-unread`: Each of the above is read as the format's reference reader reads it, and held or reported. (depends on `261222-md-text-missing-from-meaning`; related `261205-rst-view-silent-meaning-changes`)
  - `261226-names-that-lead-into-the-document`: In a Markdown view such a link is a working link with readable text, and the document comes back the same. (depends on `261226-named-links-as-structure`; related `261218-asciidoc-third-format`)
  - `261227-server-end-tests-hang`: A server that doesn't end fails its test with a message that says so, within a bounded time, and leaves no process behind. (related `261129-test-run-time`, `261018-block-view-skeleton`)
<!-- WORKBOARD:RELATIONSHIP_TREE:END -->

## 2. Inbox

<!-- WORKBOARD:INBOX:START -->
- _Inbox is empty._
<!-- WORKBOARD:INBOX:END -->

## 3. Recent Closures

<!-- WORKBOARD:CLOSED:START -->
- **[`261228-images-as-structure`]** All 2026-12-28; "before" is commit 7d060e6c over the same files. The comparisons are throwaway scripts unless a tool is 
- **[`261227-markdown-heading-links-follow-rename`]** - Law or property test: for a rename in each flavor, every same-file link that led to a heading before leads to the same
- **[`261227-admonitions-as-structure`]** All 2026-12-27; "before" is commit 89d7b57b over the same files. The comparisons are throwaway scripts unless a tool is 
- **[`261226-tables-as-structure`]** 2026-12-26. "Before" is commit 9aab559f; both binaries read the same files: this repository's 195 Markdown files as they
- **[`261226-named-links-as-structure`]** 2026-12-26. "Before" is commit a9719709; both binaries read the same files: this repository's 196 Markdown files as they
- **[`261226-definition-lists`]** Slice 1 (2026-12-26; rST, Pandoc, CommonMark and GFM; before is commit 2cc67acb, over the same files):
- **[`261225-view-asciidoc`]** - Tests: `crates/omega-cli/tests/view_adoc.rs` (native constructs in both views; an opaque in a sentence, over lines and
- **[`261224-views-drop-list-spacing-and-link-names`]** A list keeps its spacing, and a link whose name is used keeps its name, both across a view and back and through a write.
- **[`261224-three-way-merge`]** *Observed*, 2026-12-24, `merge3`, `save-view --base` and `merge-driver`:
- **[`261224-settle-conflicts-in-block-view`]** *Observed*, 2026-12-24:
<!-- WORKBOARD:CLOSED:END -->
