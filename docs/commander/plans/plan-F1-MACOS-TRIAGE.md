# Plan F1-MACOS-TRIAGE

Date: 2026-12-25 · Host: macOS 27.3.1 (26C91), Apple M1 (arm64) · Budget cap: $1.50

## Intake

- Observable result: re-verified alpha gate on macOS Apple Silicon, macOS issues #187, #1548, #2697, #3264,
  #1317, #1318 triaged, and the highest-severity reproducible macOS bug (#187 right-click) fixed with a test.
- Classification: triage + bugfix.

## Issue triage (initial, from tracker)

| Issue | State | macOS scope | Notes |
|---|---|---|---|
| #187 right click not working | OPEN | yes (reported macOS 27, M1 Pro in comments) | fix target |
| #1548 runtime language switch breaks menus/dropdowns | OPEN | yes | menus fixed by #1540 (496b1899a); dropdowns + missing glyph names open |
| #2697 fullscreen 120→60 fps on macOS 27 | OPEN | yes | needs pacing recon |
| #3264 Eyedropper clears text selection | CLOSED | yes | fixed in #3323, expected v0.23.0 |
| #1317 macOS shortcut standardisation (suite-wide) | OPEN | yes | coordination/standard; overlaps #1318 |
| #1318 standard macOS Settings/Hide shortcuts | CLOSED | yes | merged and verified on Apple Silicon macOS 27 |

## Alpha gate re-verification

Rows in docs/roadmap.md alpha gate; re-verify on host before closing.

## Host verification (macOS 27.3.1 26C91, Apple M1 arm64, 60 Hz built-in display)

- #187: NOT reproduced on current main. Live app (`target/debug/designcraft --sample --control 7979`)
  opens the canvas context menu with `ui.click {button: right}`, with a real CoreGraphics right-click
  (`kCGEventRightMouseDown` at the frame) and with real Ctrl+left-click. Existing kittest covers it.
  Likely fixed by the 2026-11-23 context-menu rewrite (1e7a67dac). Recommendation: close after reporter check.
- #1548: menus and shortcuts work after runtime switch (it → hu → it; `ui.menu.invoke view.rulers` toggles);
  in-window dropdowns open after switch (Preferences language `Select` opens). REPRODUCED: Georgian
  name `ქართული` renders as 7 tofu boxes in the Interface Language list (macOS 27 has no candidate in
  `SYSTEM_UI_FONTS` Geor; Hebrew renders via Arial Hebrew).
- #2697: not reproducible on this host (built-in LCD is 60 Hz, no ProMotion). Presentation fullscreen
  holds ~61 fps (windowed ~40-59 debug). Needs a 120 Hz Mac to verify the 120→60 report.
- #3264: closed, fixed by #3323 (v0.23.0).
- #1317: open, suite-wide coordination. DesignCraft side still conflicts on current main:
  Preferences Cmd+K, Frame Edges Cmd+H, High Quality Display Opt+Cmd+H in `engine.commands`.
- #1318: CLOSED UNMERGED (closed 2026-10-26 by author, no merge commit, commit fe9f0432 absent);
  main still has the conflicting defaults above. Follow-up candidate.
- Alpha gate: previously failing row "Flow a long story" (Primary Text Frame autoflow, #165) re-verified
  on current main: primary story with 120 paragraphs autoflowed 1 → 3 pages; deleting pages removed
  them and stayed deleted (overset text stayed in remaining frame). Row now passes; #165 closed.

## Fix target

Highest-severity reproducible bug in scope: #1548 residual — Georgian interface-language name is tofu
on macOS. Minimal fix in `crates/ui-egui/src/theme.rs` (`SYSTEM_UI_FONTS` Geor candidates) + regression test.

## Fix implemented (#1548 residual)

- `crates/ui-egui/src/theme.rs`: `SYSTEM_UI_FONTS` "Geor" candidates now list macOS stock families first:
  "Helvetica Neue", "Helvetica", then "Segoe UI", "Sylfaen", "Arial Unicode MS", "Noto Sans Georgian",
  "DejaVu Sans". `Arial Unicode MS` was moved after the Windows families along the reviewer's note so
  Windows with Office installed keeps Segoe UI.
- Regression test `installed_georgian_face_gives_georgian_glyphs` in `japanese_font_tests`: synthetic
  `Helvetica Neue` face in a temp `FontDb` must be picked for "Geor" and give 'ა' in proportional.
  Fails without the candidate change (0 passed / 1 failed), passes with it (14 passed in module).
- End-to-end on macOS 27.3.1 (26C91), Apple M1: rebuilt app; Preferences › General › Interface Language
  list now renders `ქართული` (previously 7 tofu boxes); `עברית`, `العربية`, `日本語`, `简体中文` unchanged.
- Reviewer: PASS (0 high/medium, 2 low, 2 info).

## Tasks

1. explore: done (context menu path, runtime language switch, fullscreen pacing).
2. general: done — minimal fix for #1548 Georgian name fallback + regression test.
3. reviewer: done — PASS.
4. verifier: running — cargo test -p designcraft-ui-egui, clippy, cargo xtask layers, cargo xtask ci.

## Cost log

- baseline: $0.03 (opencode stats --cost --days 1)
- after live repro work: $0.14
