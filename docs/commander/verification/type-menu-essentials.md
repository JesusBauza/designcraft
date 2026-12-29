# TYPE-MENU-ESSENTIALS verification

- Date: 2026-12-28
- Host: macOS 27.3.1 (26C91), Apple M1 arm64
- Task: Type menu essentials — complete Insert Special Character / Insert White Space / Insert Break
  Character menus with InDesign default shortcuts, Change Case (already all four cases), Glyphs panel
  Show filter (Entire Font, Alternates, OpenType categories) and double-click insertion.

## What changed

- Type menu (`crates/ui-egui/src/menus/tables.rs`): Symbols add Dagger (U+2020) and Double Dagger
  (U+2021); Insert White Space adds Ideographic Space (U+3000) completing InDesign's 12 white spaces;
  Other adds Zero Width Non-Joiner (U+200C). Special Characters panel lists the daggers too.
- Dedicated insert commands with InDesign default shortcuts (`menus/ui_commands.rs`, `run.rs`,
  `state.rs`, `invoke.rs`): Nonbreaking Space `Cmd+Alt+X`, Discretionary Hyphen `Cmd+Shift+-`,
  Nonbreaking Hyphen `Cmd+Alt+-`, Em Dash `Alt+Shift+-`, En Dash `Alt+-` beside Em/En Space
  (`Cmd+Shift+M`/`Cmd+Shift+N`), Indent to Here (`Cmd+\`), Current Page Number (`Cmd+Alt+Shift+N`).
  Menu rows carry null params so the macOS menu bar has accelerators; Option+symbol chords stay in-app
  (they type characters on macOS). `TEXT_INSERTS` keeps them out of focused fields/dialogs.
- `text.insert` optional `features?: [tags]` (`crates/engine/src/cmd/text/edit.rs`): applied per
  inserted run and paragraph from the inserted text's own format, keeping typing/selection/paragraph
  inherited features, in the same undo step (tracking and normal branches).
- Fonts: `AlternateGlyph` and `alternate_glyphs(face, tags)` (`crates/fonts/src/features.rs`);
  render `glyph_id_grid` (`crates/render/src/glyphs.rs`).
- Glyphs panel (`crates/ui-egui/src/panels/glyphs.rs`): Show filter for Entire Font, Alternates and
  the OpenType categories the face offers (Stylistic Alternates, Access All Alternates, Swashes,
  Titling/Contextual Alternates, Stylistic Sets, Small Capitals, Oldstyle/Lining/Tabular/Proportional
  Figures, Fractions, Ordinals, Superscript, Subscript), cached per face/scope/font-reload epoch and
  rendered by glyph id; single click selects, double-click or Enter/Space inserts; alternates insert
  their base character with `features: [tag]`; Recently Used stores the feature; accessible cell names
  include the feature. Find/Change's glyph chooser keeps single-click picking (`GridOptions
  { pick_on_click }`).
- Docs: `docs/user/reference/commands.md` regenerated for `text.insert`; `docs/target-app-parity.md`
  and `ROADMAP.md` updated. Plan: `docs/commander/plans/plan-TYPE-MENU-ESSENTIALS.md`.

## Commands run (verifier, macOS 27.3.1 arm64)

| Command | Result |
|---|---|
| `cargo fmt -p designcraft-fonts -p designcraft-render -p designcraft-engine -p designcraft-ui-egui -- --check` | exit 0 |
| `cargo test -p designcraft-fonts --lib features` | 3 passed, 0 failed |
| `cargo test -p designcraft-render --lib glyphs` | 5 passed, 0 failed |
| `cargo test -p designcraft-engine --lib cmd::text::edit` | 24 passed, 0 failed |
| `cargo test -p designcraft-engine --lib cmd::text` | 115 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib menus::tests` | 145 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib panels::special_characters` | 1 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib panels::glyphs` | 24 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib find_glyph` | 1 passed, 0 failed |
| `cargo test -p designcraft-ui-egui --lib find_change_glyph_loaded_from_the_glyphs_panel_is_found` | 1 passed, 0 failed |
| `cargo clippy -p designcraft-fonts -p designcraft-render -p designcraft-engine -p designcraft-ui-egui --all-targets -- -D warnings` | clean (only pre-existing manifest warnings) |
| `cargo xtask layers` | OK: 21 crates, no layering violations |
| `cargo xtask ci` | not run: known pre-existing unrelated `crates/engine/src/tests.rs` free_transform failure; targeted gates run instead |

`git status --short` identical before and after the verifier runs (77 entries, prior-session changes
untouched).

## Review

- Cycle 1 (reviewer): FAIL — major: `apply_insert_features` resolved from the wrong run (boundary
  read); Find/Change chooser single-click regression; Recently Used lost the alternate feature;
  minors: cache invalidation after font reload, `cell_at` right-edge clamp, categories computed one
  frame stale, Show select width, accessible names without feature, dash/hyphen handler guard/tests.
- Fix cycle 1: all above fixed with regression tests (typing format at caret > 0, replaced selection,
  multi-paragraph insert, pick-on-click chooser with no double pick, recent alternate reinsert, epoch
  cache keys, cell_at bounds, filter ordering/width, accessible names, menu guard/native-focus tests).
- Cycle 2 (reviewer): PASS — no blocking/major/medium findings; one pre-existing note on the unused
  legacy `grid()` helper's edge clamping.

## Residuals

- Zero Width Joiner (U+200D) is not in the Other submenu or panel (InDesign lists it beside Zero
  Width Non-Joiner in some versions); it also has no hidden-character mark.
- `alternate_glyphs` lists one alternate per character (first matching tag), so a character with
  several stylistic-set alternates shows only the first in a combined category.
- Glyph category cells are retained in egui temp data per visited family/style/scope/epoch for the
  session (no eviction); category building shapes each character per offered category without a
  cross-category cache.
- The legacy non-framework `glyphs::grid` helper (unused by the app) keeps single-click picking and
  the old edge clamp.
- New UI labels ("Show", "Entire Font", category names, new footer) are English keys relying on the
  English fallback; translations are left to storytold/craft-i18n per AGENTS.md.
- Full `cargo xtask ci` not run (known pre-existing engine free_transform failure).
