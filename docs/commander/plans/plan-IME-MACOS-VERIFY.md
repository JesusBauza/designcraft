# Plan: IME-MACOS-VERIFY

Date: 2026-12-27. Host: macOS 27.3.1 (26C91), Apple M1 arm64.
Type: verification + bugfix if needed. Budget: estimate $0.40, cap $1.00 (budget agent: GO).

## Goal

Confirm canvas IME composition (#322) works on macOS with real system input methods
(Japanese, Chinese, Korean, Vietnamese), document exact manual steps and outcomes,
and fix any reproducible bug with a test.

## Recon summary (explore)

- Canvas IME handler: `crates/ui-egui/src/canvas/ime.rs:57-106` (Preedit/Commit/DeleteSurrounding,
  stale-event dropping, `\n` commit confirmation), dispatch `crates/ui-egui/src/canvas/input.rs:631`.
- Host macOS path: `apps/designcraft/src/main.rs:113,141-157` (poll selected input source,
  `discard_marked_text`), `crates/ui-egui/src/app/ime.rs:16-29`.
- Engine side: `crates/engine/src/tooling.rs` (`wants_text`, `tool_preedit`, `tool_composing`, `ime_commit`, ...).
- Existing automated coverage: `crates/ui-egui/src/canvas/tests.rs:3195` (dead keys), `:3955-4160`
  (commit/delete/undo), `:4758-4816` (Japanese input source modes), `canvas/successor_tests.rs:266`;
  engine `crates/engine/src/tests/ime.rs`. None use a real system IME (#322 open).
- Control channel: `ui.ime` is synthetic only; `ui.tool.select`, `frame.create`, `text.select`,
  `story.get`, `ui.screenshot`, `ui.pointer`/`ui.click` for setup and inspection.
- Host readiness: TIS enable works; TISSelectInputSource returns -50 on macOS 27; switching works
  via system shortcut ⌃⌥Space (System Events key code 49 with control+option). Installed+selectable:
  Japanese Romaji `com.apple.inputmethod.Kotoeri.RomajiTyping`, Simplified Chinese Pinyin
  `com.apple.inputmethod.SCIM.ITABC`, Korean 2-Set `com.apple.inputmethod.Korean.2SetKorean`,
  Vietnamese Telex `com.apple.inputmethod.VietnameseIM.VietnameseTelex`, Vietnamese layout
  `com.apple.keylayout.Vietnamese` (dead keys).

## Tasks (disjoint)

1. **[done] explore** — recon above.
2. **[done] budget** — GO, $0.40 estimate, cap $1.00.
3. **general — real-IME manual verification** (deliverable: `docs/commander/verification/ime-macos-verify.md`
   + results message). Build current tree (`cargo build -p designcraft`), launch with isolated
   `DESIGNCRAFT_CONFIG_DIR` + `--sample --control 7979`, enable the IMEs via TIS, drive real
   keystrokes through the system IME (System Events / CGEvent helper in temp dir), control channel
   for setup and `story.get` inspection, screenshots at preedit and commit. Cover at least
   Japanese + Chinese fully; Korean + Vietnamese + dead keys if feasible within budget.
   Steps: preedit shown in place, caret moves, space/enter commit, number pick if applicable,
   cancel (Esc) keeps/clears marked text correctly, backspace during preedit, click-away mid-composition,
   one undo step for a commit, no duplicate text after commit. If a bug reproduces: minimal fix
   + failing-then-passing test. Restore enabled input sources and close the app at the end.
   Acceptance: documented steps (commands, input source ids) and outcomes with story text before/
   after; explicit PASS/FAIL per case.
4. **reviewer** — adversarial review of verification evidence and any diff: dead keys, composition,
   commit, stale events, cancel; PASS/FAIL with file:line.
5. **verifier** — run relevant tests (`cargo test -p designcraft-ui-egui --lib canvas::tests` or the
   specific IME tests; `cargo test -p designcraft-engine --lib tests::ime`; any new test), clippy/fmt
   on touched crates, `cargo xtask layers`.

## Constraints

- No GitHub writes, no commits. Restore the input-source enabled set after verification.
- Max two review-fix cycles. Escalate if over budget.
- Do not implement code in Commander; general does the edits.
