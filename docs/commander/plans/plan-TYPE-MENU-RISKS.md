# Plan: TYPE-MENU-RISKS (follow-up to TYPE-MENU-ESSENTIALS)

Date: 2026-12-28. Host: macOS 27.3.1 (26C91), Apple M1 arm64.
Budget: estimate $0.60, cap $1.20 (budget agent WARN; monthly remaining $1.96).

## Risks addressed

1. Zero Width Joiner (U+200D) missing from Other menu and Special Characters panel, and no hidden
   mark. Add `MarkKind::Joiner` in `crates/compose/src/hidden.rs` (`mark_for` U+200D, `is_point`),
   paint a chain-link mark in `crates/ui-egui/src/canvas/hidden_marks.rs` (no hidden-font glyph),
   add menu row + panel entry + canvas/menu tests.
2. `alternate_glyphs` collapsed a character to its first matching tag. Return one entry per
   (character, tag) that changes its glyph, dedup by (character, gid) keeping the first tag, sorted
   by character then tag order; update font tests.
3. Glyph category building called `alternate_glyphs` once per category and retained every visited
   face's cells for the session. Batch: one `alternate_glyphs` call over the union of candidate tags,
   then group per category by tag membership/dedup; bound the category cache with a small LRU (cap 4
   faces) keyed by family/style/scope/font-reload epoch, with a unit test on the cache.
4. Legacy unused `glyphs::grid` helper kept old single-click picking and edge clamp. Remove it if
   unused across the workspace (keep `framework_grid` path).
5. i18n: new labels stay English keys with English fallback per AGENTS.md rule 16 (translations go
   to storytold/craft-i18n); no code change, recorded as accepted.
6. Docs: `docs/target-app-parity.md` bullets mention Zero Width Joiner and full alternates; state,
   verification, budget updated.

## Tasks (disjoint files)

- R1 (general): compose `hidden.rs`, ui-egui `canvas/hidden_marks.rs`, `canvas/tests.rs`,
  `panels/special_characters.rs`, `menus/tables.rs`, `menus/tests.rs`. Cap $0.35.
- R2 (general): fonts `features.rs`, ui-egui `panels/glyphs.rs`. Cap $0.35.
- R3 (reviewer): confirm both fixes, no new defects. Cap $0.15.
- R4 (verifier): targeted tests, fmt, clippy, `cargo xtask layers`. Cap $0.15.
