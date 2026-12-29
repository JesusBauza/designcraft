# Plan: STYLE-EDIT-RELIABILITY

Type: bugfix + test. Scope: style panel edit/delete path (#169) and caret formatting path (#289).
macOS 27.3.1 (26C91), Apple M1 arm64.

## Intake / recon

- Tracker: #169 and #289 are CLOSED upstream (PR #171/#225 wired `style.paragraph.delete` /
  `style.character.delete` and panel edit/delete; #84 added `TypingFormat` caret state). Current
  HEAD `aa3b8c146` has both features, but `docs/gaps.md` gap 11 and `docs/roadmap.md` M3 still list
  them.
- Style panel path: `crates/ui-egui/src/panels/styles.rs` (row menu Edit/Delete → `Act::Options` /
  `Act::Delete`, `finish` at `:113-139`; Delete key `delete_key` `:440-447`), `dialogs.rs`
  (`open_style_options` `:6425`, `confirm_paragraph_style_options` `:5979`, character options
  `:4734`), `dialogs/style_forms.rs` (options forms, delete dialog `:714`, `confirm_delete` `:942`).
  Engine: `crates/engine/src/cmd/style/paragraph.rs` `edit_para` `:721`, `edit_char` `:1079`,
  `delete_para/delete_char` `:814-820`, `delete.rs` `style.delete`. Control-channel probe
  (macOS app `--control 7979`): paragraph edit (indents) and delete dialog both apply; character
  edit (tracking) and delete dialog both apply and preserve look. Existing tests cover pieces
  (panel double-click opens options; Delete key opens dialog; style_forms confirm tests; engine
  edit/delete tests) but not the full panel → dialog → OK → text/style journey for edit and delete
  of both kinds, nor nested/GREP/based-on preservation through a panel edit.
- Caret formatting path: `crates/engine/src/cmd/text/format.rs` `TypingFormat` `:77-153`,
  `format_chars` caret branch `:359-383`, `set_typing_char_style` `:112-135`,
  `apply_typing_format` `:885-896`; `text.insert` `cmd/text/edit.rs:109,213-243`. Probe: pending
  `type.char` at a caret survives `style.paragraph.apply`, `style.paragraph.edit`,
  `style.character.apply`, `style.character.edit`, and dialog preview/OK. **Reproduced bug**:
  `style.paragraph.redefine` (and `style.character.redefine`) run `s.typing_format = None` after
  success (`cmd/style/paragraph.rs:413-415`). At a caret with a pending character style
  (`style.character.apply` → `Emph`) then `style.paragraph.redefine {"name":"Body"}`, inserting
  "A" gives A `characterStyle: "[None]"`, underline false (expected Emph/underline). Pending
  `type.char` attrs are absorbed into the redefined style (`effective_char_format` includes
  pending) but clearing the whole typing format drops the pending style too.

## Tasks (disjoint file ownership)

1. `general` — **#289 caret formatting survives a style redefine** (owns
   `crates/engine/src/cmd/style/paragraph.rs`):
   - In `redefine`, after success keep the pending `TypingFormat`'s character style (and
     cleared/clear_inherited choices) waiting at the caret; only the pending `attrs` already
     absorbed into the redefined style are cleared (`f.attrs = CharAttrs::default()`,
     `f.cleared.clear()`), or an equivalent minimal fix. Do not leave absorbed attrs as local
     overrides on typed text: after a later `style.paragraph.edit`, text typed at that caret must
     follow the style.
   - Regression tests in `redefine_tests` (paragraph.rs):
     a) pending `style.character.apply` Emph at a caret, then `style.paragraph.redefine` of Body
        (with pending `type.char` size 48 too), then `text.insert "A"`: A must have characterStyle
        Emph, underline true, size 48; edit Body size 30 → A size 30 (follows style, no stale
        local size override). Fails before fix (A gets `[None]`, size 12).
     b) `style.character.redefine` after pending `style.character.apply` + `type.char` at a caret
        in plain text: typed text takes the redefined style and follows a later style edit; fails
        before fix.
     c) Keep existing redefine tests passing.
   - Commands: `cargo test -p designcraft-engine --lib cmd::style::paragraph::redefine_tests`,
     `cargo fmt -p designcraft-engine -- --check`. No other files.
2. `general` — **#169 panel edit/delete journeys** (owns
   `crates/ui-egui/src/panels/styles.rs` tests; may touch `crates/ui-egui/src/dialogs/style_forms.rs`
   or `dialogs.rs` only if a UI bug is found; do NOT touch engine files):
   - Add harness tests in `panels/styles.rs` `mod tests` exercising the real panel UI:
     a) paragraph style edit from the panel (double-click row or row menu → options dialog →
        change an Indents field → OK) updates the style definition and text using it; include a
        child style `basedOn` it plus nested/GREP settings and assert they survive the edit and
        the child resolves the new value.
     b) paragraph style delete from the panel (context menu Delete or Delete key → Delete
        Paragraph Style dialog → OK): style gone, text reassigned with Preserve Formatting
        default (look kept), list no longer shows it.
     c) character style edit and delete from the Character Styles panel the same way (edit
        tracking/size → text updates; delete → style gone, text falls back to `[None]` with look
        kept).
     d) If any journey fails, fix the minimal UI/controller defect in owned files; if the fault
        is in engine code, stop and report exact failing test + cause instead of editing engine
        files.
   - Commands: `cargo test -p designcraft-ui-egui --lib panels::styles::tests`,
     `cargo fmt -p designcraft-ui-egui -- --check`.
3. `reviewer` — adversarial review: confirm `redefine` preserves pending typing char style and
   no stale override; tests fail before / pass after (reason about diff); nested/GREP/based-on
   behavior intact; panel edit/delete test non-tautological; findings by severity with file:line,
   PASS/FAIL.
4. `verifier` — run `cargo test -p designcraft-engine --lib cmd::style`, `cargo test -p
   designcraft-engine --lib cmd::text::format`, `cargo test -p designcraft-ui-egui --lib
   panels::styles::tests`, `cargo test -p designcraft-ui-egui --lib dialogs::style_forms`, clippy
   on touched crates, `cargo fmt --check`, `cargo xtask layers`. Note any pre-existing unrelated
   failures.

## Budget

Requested cap $3.00; budget agent GO (today ~$0.76, 30-day stats 11.18 vs budget.json 10.86;
estimate $1.50). Probe cost from this task's cap.
