# Plan: TOC-REGRESS

Goal: confirm document-level TOC generate/update/save/reopen on macOS (macOS 27.3.1, Apple M1
arm64) keeps entries and styles, and add the missing regression test. Book-level TOC out of scope.

## Recon findings

- Commands: `toc.generate` (`crates/engine/src/cmd/toc.rs:19-27`, impl `generate_impl` `:729-813`),
  `toc.update` (`:28-36`, impl `update` `:585-619`), `toc.entries` (`:37-47`), `toc.sourceStyles`
  (`:48-61`), `toc.style.save` (`:62-70`, impl `:696-712`), `toc.style.delete` (`:71-90`),
  `toc.styles` (`:91-93`). Registered `crates/engine/src/cmd.rs:91`, `:288`.
- `fill` (`toc.rs:448-520`) collects headings (`collect` `:366-410`), creates missing generated
  paragraph styles `TOC Title` / `TOC Level n` via `ensure_styles` (`:412-444`, only missing styles,
  existing ones kept), writes story paragraphs with `entry_style` or `TOC Level n` (`:500`, `:512-515`)
  and character-style spans for page number/separator (`:468`, `:509-511`).
- Model: `Document.tocs: Vec<Toc>` and `Document.toc_styles: Vec<TocStyle>`
  (`crates/doc/src/lib.rs:1475-1481`); `Toc` `:1750-1773`, `TocStyle` `:1714-1731`, `TocEntry`
  `:1623-1647`, legacy single-`toc` alias `:1477`, `:1679-1700`.
- Native save/load: `designcraft_format::save`/`load` (`crates/format/src/lib.rs:23`, `:92`)
  serializes the whole `Document`; engine uses it at `crates/engine/src/cmd/file/bytes.rs:16`, `:157`.
  `file.saveAs` / `file.close` / `file.open` in `crates/engine/src/cmd/file/save.rs`,
  `crates/engine/src/cmd/file/open.rs:130-195`.
- Existing coverage: `toc.rs` unit tests (`:819-1241`) cover generate/update/entry style, char
  styles, sort, bookmarks, TocEntry serde, two saved TOC styles, legacy single-TOC load; IDML
  round-trip tests (`crates/engine/src/tests/idml.rs:845-991`); Entire-Book native save/open only
  asserts `scope` (`crates/engine/src/cmd/toc/book_tests.rs:90-94`, `:377-418`); format tests
  round-trip hand-built `Toc` without styles/generate/update (`crates/format/src/tests.rs:817-848`).
- Gap: no test does document-level `toc.generate` (with configured `entryStyle`/`titleStyle`/TOC
  style and character styles) -> native save -> close/reopen -> verify story text, paragraph
  styles, character runs, `Document.tocs`, `Document.toc_styles` and style definitions -> heading
  edit -> `toc.update` after reopen -> verify entries and styles still intact.
- Tracker scan: no `macos`-labelled issue mentions TOC (`gh issue list --search "toc label:macos"`
  empty). Open TOC issues #5065, #4267, #4266, #4792, #1634, #4975 carry no macOS label and are
  shared-code parity bugs (bookmarks, default style tab order, Replace Existing matching, style
  delete wildcard, tab leaders, heading numbering) outside this save/reopen scope.
- Probe on current working tree (headless `designcraft-cli` 27 Dec build, temp dir): generated TOC
  from saved TOC style with `entryStyle`/`titleStyle`/`pageNumberStyle`, saved `.designcraft`,
  reopened: story text, paragraph styles (`Entry Custom`, `TOC Level 2`), char style `Folio`,
  `tocs`, `tocStyles`, `TOC Title`/`TOC Level 1`/`TOC Level 2` definitions all intact; after heading
  edit `toc.update` updated text and kept styles. No reproducible bug.

## Tasks (disjoint)

1. `general` — test-only change in `crates/engine/src/cmd/toc.rs` `mod tests` (no production code
   unless a reproducible bug is found; report before fixing anything beyond tests):
   - Add `document_toc_entries_and_styles_survive_native_save_reopen_and_update`:
     - Use `doc_with` headings (`Head` level 1, `Sub` level 2), create custom paragraph styles
       `TOC Entry` (e.g. `leftIndent` 24) and `Contents Title`, custom character style `Folio`;
       customize generated `TOC Level 2` after first generate via `style.paragraph.edit` (e.g.
       `leftIndent`) to prove update/save keep user edits to generated styles.
     - `toc.style.save` a TOC style with `title`, `titleStyle`, entries `entryStyle: "TOC Entry"`,
       `pageNumberStyle: "Folio"`, `separator`; `toc.generate {"style": ..., "page": page}`.
     - Capture before: story id, text, per-paragraph styles, char runs (`toc_runs`), `doc.tocs`,
       `doc.toc_styles`, cloned definitions of `TOC Entry`, `Contents Title`, `TOC Title`,
       `TOC Level 1`, `TOC Level 2`. Assert configured styles actually applied (title/entry
       paragraph styles, configured `entryStyle` on level-1 entries, `TOC Level 2` on level-2,
       `Folio` on page numbers).
     - Native round trip: `file.saveAs` to `tempfile::tempdir()` path, `file.close`,
       `file.open`; assert reopened doc has same story id, text, paragraph styles, char runs,
       `doc.tocs`, `doc.toc_styles`, style definitions, `doc.check()` passes.
     - Edit a heading story (`story.replaceRange`), run `toc.update {}` on reopened document;
       assert updated heading text appears, entry count same, configured paragraph styles and
       `TOC Level 2` custom edit still on entries, `Folio` still on page numbers, `toc.style`
       and entry settings kept, generated styles not overwritten.
   - Constraints: do not touch production code unless test exposes a real bug (report first);
     do not touch other dirty files (`theme.rs`, `place_text.rs`, etc.); follow rule 28 (assert
     relations/equality across reopen, not arbitrary exact timings).
   - Commands: `cargo test -p designcraft-engine --lib cmd::toc::tests::document_toc_entries_and_styles_survive_native_save_reopen_and_update`,
     then `cargo fmt -p designcraft-engine -- --check`.
2. `reviewer` — adversarial review: verify the test genuinely checks configured paragraph styles
   (entryStyle/titleStyle/generated TOC Level n/char styles), would fail if entries or styles were
   dropped on save/reopen or if `toc.update` overwrote custom styles, and no production code
   changed. Report findings by severity with `file:line`, PASS/FAIL.
3. `verifier` — run `cargo test -p designcraft-engine --lib cmd::toc::tests` (all TOC unit tests),
   `cargo test -p designcraft-engine --lib cmd::toc::book_tests` optional/budget, `cargo clippy -p
   designcraft-engine --all-targets -- -D warnings`, `cargo fmt -p designcraft-engine -- --check`,
   `cargo xtask layers`. Report commands + summaries. Full `cargo xtask ci` not run (known
   pre-existing `free_transform` failure at `crates/engine/src/tests.rs:2686`, budget).

## Budget

Estimate $0.12, cap $0.20. Before task: monthly spent 10.68 / 16.0 (GO), today $0.27; probe paid
from this task's cap.
