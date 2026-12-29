# TYPE-MENU-RISKS verification (follow-up to TYPE-MENU-ESSENTIALS)

- Date: 2026-12-28
- Host: macOS 27.3.1 (26C91), Apple M1 arm64
- Task: attend TYPE-MENU-ESSENTIALS residuals.

## What changed

- `crates/compose/src/hidden.rs`: `MarkKind::Joiner` (U+200D, point mark, `mark_for`), cluster-following
  mark emission for characters the shaper folds into the preceding glyph's cluster, placed with
  `cluster_following_x` (`g.rtl ? g.x : g.x + g.adv`) so RTL clusters sit on their reading-order side.
- `crates/ui-egui/src/canvas/hidden_marks.rs`: manual two-ring chain-link paint for `Joiner` (no hidden
  font glyph); canvas test checks the rings' bounds centre against the mark position across zooms.
- `crates/ui-egui/src/panels/special_characters.rs`, `menus/tables.rs`: Zero Width Joiner in
  Special Characters panel and Type ▸ Insert Special Character ▸ Other; menu tests updated.
- `crates/fonts/src/features.rs`: `alternate_glyphs` returns one entry per (character, tag) that
  substitutes a different glyph (same gid may appear under several tags; sorted by character, caller
  tag order within a character); docs/tests updated, shared-gid fixture asserted.
- `crates/ui-egui/src/panels/glyphs.rs`: batched `build_categories` (one `alternate_glyphs` call over a
  master tag order) with `category_cells` filtering by category tags, sorting by (ch, category tag
  rank) and dedup by (ch, gid) within the category; bounded `GlyphCategoryCache` LRU (cap 4 faces,
  keyed family/style/scope/font-reload epoch); legacy unused `pub fn grid` removed; unit tests for
  shared-glyph categories, in-category dedup, and LRU replacement/eviction/epoch.
- `docs/target-app-parity.md` updated for Zero Width Joiner and multi-alternate categories.
- i18n: new labels remain English keys with English fallback per AGENTS.md rule 16 (translations in
  storytold/craft-i18n); accepted, no code change.

## Commands run (verifier, final)

| Command | Result |
|---|---|
| `cargo fmt -p designcraft-compose -p designcraft-fonts -p designcraft-ui-egui -- --check` | exit 0 |
| `cargo test -p designcraft-compose --lib hidden` | 15 passed, 0 failed |
| `cargo test -p designcraft-fonts --lib features` | 3 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib panels::glyphs` | 28 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib hidden_marks` | 1 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib menus::tests` | 145 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib panels::special_characters` | 1 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib find_glyph` | 1 passed, 0 failed |
| `cargo clippy -p designcraft-compose -p designcraft-fonts -p designcraft-ui-egui --all-targets -- -D warnings` | clean (only pre-existing manifest warnings) |
| `cargo xtask layers` | OK: 21 crates, no layering violations |
| `cargo xtask ci` | not run: known pre-existing unrelated engine `free_transform` failure |

`git status --short` identical before and after runs.

## Review

- Cycle 1 (reviewer): FAIL — major: global (ch, gid) dedup in batched `alternate_glyphs` dropped
  later-category cells (e.g. Source Serif 4 Semibold smcp 330→23, ss01 26→0); major: cluster-following
  marks at `g.x + g.adv` wrong side for RTL; test gaps (Joiner kind/position, LRU replace).
- Fix cycle 1: removed global dedup (per-category dedup remains in `category_cells`); added
  `cluster_following_x`; strengthened compose/canvas/fonts/glyphs tests. Fix agent checks:
  compose 15, fonts 3, glyphs 28, hidden_marks 1, clippy clean.
- Cycle 2 (reviewer confirmation): PASS — no blocker/major/medium; residual minor: a ZWJ folded
  inside an LTR multi-glyph Indic conjunct cluster still places at the first glyph's advance.

## Residuals

- Minor: cluster-following marks in LTR multi-glyph clusters (Indic reordered conjuncts) use the
  first glyph's advance; RTL placement is exact at `g.x`. Mark placement only, no data loss.
- Glyph texture cache (textures per query/columns) remains pre-existing unbounded egui temp data;
  only category cells are LRU-bounded (4 faces).
- Stylistic set variants that share the same glyph id are shown once within a category (dedup keeps
  the first tag); distinct glyph ids under different sets are all listed.
- i18n: new UI labels rely on English fallback (translations belong in storytold/craft-i18n).
`docs/target-app-parity.md` and verification `type-menu-essentials.md` remain accurate; full
`cargo xtask ci` not run.
