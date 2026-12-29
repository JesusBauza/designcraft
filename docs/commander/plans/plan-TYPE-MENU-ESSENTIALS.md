# Plan: TYPE-MENU-ESSENTIALS

Date: 2026-12-28. Scope: macOS Apple Silicon (shared code).
Budget: estimate $2.50, cap $5.00 (budget agent WARN: monthly remaining $2.59; hard max $2.50).

## Already on HEAD (verified)

- Type menu has Change Case (4 cases), Insert Special Character (Symbols, Markers, Hyphens and Dashes,
  Quotation Marks, Other), Insert White Space (11 items), Insert Break Character (7 items):
  `crates/ui-egui/src/menus/tables.rs:184-294`.
- `type.changeCase` engine command supports upper/lower/title/sentence: `crates/engine/src/cmd/text.rs:428`,
  `crates/engine/src/cmd/text/edit.rs:614-708`.
- Special Characters panel lists the menu characters and inserts on double-click/Enter:
  `crates/ui-egui/src/panels/special_characters.rs:102-162, 211-243`.
- Hidden-character marks cover every white space/break code point:
  `crates/compose/src/hidden.rs:149-193`, painted by `crates/ui-egui/src/canvas/hidden_marks.rs`.
- Glyphs panel: font/style chooser, search, recent strip, grid, click/Enter/Space inserts:
  `crates/ui-egui/src/panels/glyphs.rs`.

## Gaps

1. Menu completeness: Symbols lacks Dagger (U+2020) and Double Dagger (U+2021); Insert White Space lacks
   Ideographic Space (U+3000); Other lacks Zero Width Non-Joiner (U+200C) (panel has it).
2. Shortcuts: only 4 insert actions are dedicated UI commands with InDesign default shortcuts (Em Space,
   En Space, Current Page Number, Indent to Here). Nonbreaking Space, Discretionary Hyphen,
   Nonbreaking Hyphen, Em Dash, En Dash are parameterised `text.insert` rows with no shortcut/native
   accelerator.
3. Glyphs panel: no category filter (Entire Font / Alternates / other OpenType categories); single click
   inserts directly instead of selecting, with double-click inserting.
4. `text.insert` cannot apply OpenType features to inserted text, needed for inserting an alternate glyph
   from a filter category as its base character with the feature on.

## Tasks (disjoint files)

### T1 — menu completeness + insert shortcuts (general, high) — cap $0.70
Files: `crates/ui-egui/src/menus/{tables.rs,ui_commands.rs,run.rs,state.rs,invoke.rs,tests.rs}`,
`crates/ui-egui/src/panels/special_characters.rs`.
- Add Dagger/Double Dagger/ Ideographic Space/Zero Width Non-Joiner menu rows; panel entries for daggers.
- Dedicated UI commands (null params, InDesign default shortcuts): Nonbreaking Space Cmd+Alt+X,
  Discretionary Hyphen Cmd+Shift+-, Nonbreaking Hyphen Cmd+Alt+-, Em Dash Alt+Shift+-, En Dash Alt+-.
- Enablement, TEXT_INSERTS guard, menu rows switched to the commands.
- Tests: full standard menu list inserts and renders expected hidden marks; shortcuts insert chars, unique,
  no conflict with macOS-standard/reserved chords.

### T2a — glyph filter API + `text.insert` features (general, high) — cap $0.80
Files: `crates/fonts/src/{features.rs,lib.rs}`, `crates/render/src/glyphs.rs`,
`crates/engine/src/cmd/text/{edit.rs,text.rs}`, `docs/user/reference/commands.md` (regen).
- `designcraft_fonts::AlternateGlyph { ch, gid, feature }` and
  `alternate_glyphs(face, tags) -> Vec<AlternateGlyph>` (single-char shaping per offered tag).
- `designcraft_render::glyphs::glyph_id_grid(db, family, style, gids, cols, cell, color)`.
- `text.insert` optional `features?: [tags]` applying the features to the inserted run only.
- Tests for each; regenerate command reference.

### T2b — Glyphs panel filter + double-click (general, high) — cap $1.00 (after T2a)
Files: `crates/ui-egui/src/panels/glyphs.rs`, `crates/ui-egui/src/dialogs/find_glyph.rs`.
- "Show" filter: Entire Font + offered OpenType categories (Alternates first, then Stylistic Alternates,
  Access All Alternates, Swashes, Titling Alternates, Contextual Alternates, Stylistic Sets, Small
  Capitals, Oldstyle/Lining/Tabular/Proportional Figures, Fractions, Ordinals, Superscript, Subscript),
  cached per face; grid renders alternate glyph ids.
- Single click selects (info line), double-click / Enter / Space inserts; chosen alternate inserts base
  char with `features: [tag]` (single undo step).
- Update existing tests (grid helper double-clicks), add select-vs-insert and filter tests.

### T3 — review (reviewer, max) — cap $0.35
Adversarial review of the full diff: shortcut conflicts with macOS standard/reserved chords, menu/panel
consistency, feature insertion correctness/undo, filter cache invalidation, tests, layering.

### T4 — verify (verifier) — cap $0.20
Targeted tests (engine text/type, fonts, render, ui-egui menus/special_characters/glyphs/find_glyph),
fmt, clippy on touched crates, `cargo xtask layers`.

## Acceptance

- Every standard InDesign white space, special character and break character is insertable from the Type
  menu and renders its hidden-character mark.
- Change Case has all four cases (existing).
- Glyphs panel filters by Entire Font / Alternates / offered categories and inserts on double-click.
