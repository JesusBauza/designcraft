# Canvas IME on macOS — manual verification (#322)

- Date: 2026-12-27
- Host: macOS 27.3.1 (26C91), Apple M1 arm64
- Scope: Type tool canvas IME path (`crates/ui-egui/src/canvas/ime.rs`, host
  `apps/designcraft/src/main.rs`, engine `crates/engine/src/tooling.rs`) with real macOS input
  methods: Japanese, Simplified Chinese, Korean, Vietnamese, and keyboard-layout dead keys.
- Result: Japanese PASS, Chinese PASS, Korean FAIL before fix → PASS after fix, Vietnamese PASS,
  dead keys PASS. One reproducible bug found (Korean 2-Set) and fixed by a winit rev bump plus a
  regression test.

## Build and harness

- Binary: `target/debug/designcraft`, mtime `Dec 27 21:01:20 2026`, size 481,661,160 bytes,
  sha256 `7c68a444e0f605f2b1fbdf722b40e2a016c78e66d4efebb8210c6ca013e3d4d5`
  (HEAD `aa3b8c146` plus the pre-existing unrelated uncommitted working-tree work; this task also
  changed `Cargo.toml`, `Cargo.lock`, `crates/ui-egui/src/canvas/tests.rs` and added this file).
- Launch (isolated profile):
  `DESIGNCRAFT_CONFIG_DIR=$T/config target/debug/designcraft --sample --control 7979`
  where `$T=/private/var/folders/7x/9p9rhx710fvd718p0510qd2c0000gn/T/opencode/ime-verify`.
  App log showed Metal on Apple M1, no panics.
- Control channel: `target/debug/designcraft-cli app --method <method> '<json>'` and
  `app <command> '<json>'` (e.g. `frame.create`, `text.select`, `story.get`, `edit.undo`,
  `edit.redo`, `ui.tool.select {"tool":"type"}`, `ui.screenshot {"path":...}`,
  `ui.pointer` for a canvas click at `[120,100]` in canvas space, `app.quit`).
- Setup per case: sample document, `frame.create {"rect":[72,72,540,300],"content":"text"}`,
  `ui.tool.select {"tool":"type"}`, `text.select` caret at 0, canvas click via `ui.pointer`,
  DesignCraft process set frontmost (and re-checked as frontmost) before real keystrokes.
  Observations: `story.get` after each key (marked/preview text shows in the story during
  composition) and `ui.screenshot` PNGs in `$T/shots/`.
- Input-source switching: `TISSelectInputSource` returns `-50` (paramErr) on this macOS, so
  sources were switched with the system shortcut through System Events
  (`key code 49 using {control down, option down}`, i.e. ⌃⌥Space), reading the current source
  with `TISCopyCurrentKeyboardInputSource` after each press until the target id appeared.
  `TISEnableInputSource`/`TISDisableInputSource` worked for enabling the installed sources.
- Keystrokes: System Events `keystroke "text"` for Japanese/Chinese; physical `key code N` events
  for Korean/Vietnamese/dead keys, because IMK-extension IMEs bypass `keystroke` (even TextEdit
  received Latin `gks`). Key codes used: g=5 k=40 s=1 r=15 m=46 f=3 t=17 i=34 e=14 n=45 c=8 h=4
  a=0 o=31 space=49 return=36 escape=53 backspace=51; Option-e key 14, Option-n 45, Option-u 32,
  Option-i 34.

### Input sources used

| Language | Input source id | Name |
|---|---|---|
| Japanese | `com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese` | Hiragana mode of Japanese – Romaji |
| Chinese (Simplified) | `com.apple.inputmethod.SCIM.ITABC` | Pinyin – Simplified |
| Korean | `com.apple.inputmethod.Korean.2SetKorean` | 2-Set Korean |
| Vietnamese | `com.apple.inputmethod.VietnameseIM.VietnameseTelex` | Telex |
| Dead keys | `com.apple.keylayout.ABC` | ABC |

## Japanese — PASS

Input source `com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese`.

- Real typing `n i h o n` → `story.get` marked text `"にほn"`; then `g o` → marked text
  `"日本語"` (macOS live conversion, not raw にほんご). Screenshots `jp_preedit_ni.png`,
  `jp_preedit_nihon.png`, `jp_preedit_nihongo2.png`, `jp_preedit_nihongo.png`.
- Space → `"日本語訳"` (candidate advanced, screenshot `jp_space_candidates.png`); Enter →
  committed `"日本語訳"` (`jp_committed.png`).
- `edit.undo` → `""` in one step (`undone: "Type"`); `edit.redo` → `"日本語訳"`.
- Esc on preedit `か`: `か` remained; typing `i` gave `かい`; undo removed all. Kotoeri ignored Esc
  because no conversion was active; the composition stayed open. OS behaviour, not an app bug.
- Backspace (key 51) during preedit: `かに` → `か` → `""` (IME removed marked chars, no commit).
- Click-away (`ui.click` screen 370,538) during preedit `すし`: `すし` kept as typed, composition
  ended; typing `a` + Enter gave `すしあ`; undo → `すし`, undo → `""` (`jp_clickaway.png`). No
  duplication, no crash.
- Plain Space in Japanese mode with no composition inserted U+3000 (len 3), per
  `japanese_input_source`; undone. PASS.

## Simplified Chinese (Pinyin) — PASS

Input source `com.apple.inputmethod.SCIM.ITABC`.

- Typed `ni` → story `"ni"`; then `hao` → `"ni hao"` (marked text shown in the story).
  Screenshots `zh_preedit_ni.png`, `zh_preedit_nihao.png`.
- Space → committed `你好` (`zh_committed_space.png`); `edit.undo` → `""` in one step.
- Fresh preedit `ni`: Esc → `""` (`zh_preedit_ni_esc.png`). Fresh `nihao`: 2× Backspace →
  `"ni h"`; Esc → `""` (`zh_after_cancel.png`). No duplication, no crash.

## Korean (2-Set) — FAIL before fix, PASS after fix

### Reproduction before the fix

Input source `com.apple.inputmethod.Korean.2SetKorean`, fresh app instance, fresh frame 64 /
story 65, caret at 0, physical key codes `g k s r m f` = `5 40 1 15 46 3`, `story.get` after each:

| Key | Expected (TextEdit) | Observed (old winit rev `60d49be`) |
|---|---|---|
| g (5) | `ㅎ` | `""` |
| k (40) | `하` | `하` |
| s (1) | `한` | `한` |
| r (15) | `한ㄱ` | `한` |
| m (46) | `한그` | `그` |
| f (3) | `한글` | `글` |

Space left `"글"`; `edit.undo` did not remove it as expected for the word. Earlier screenshots:
`ko_preedit_hangul.png`, `ko_committed.png`, `ko_stepwise.png`.

### Root cause

- With a temporary trace in `canvas/ime.rs` (since reverted; log `$T/trace2.log`), each key
  arrived as `ImeEvent::DeleteSurroundingBytes { before_bytes: 3, after_bytes: 0 }` followed by
  `ImeEvent::Commit("<syllable>")`, with no `Preedit`: key 5 → delete + `Commit("")`, 40 →
  delete + `Commit("하")`, 1 → delete + `Commit("한")`, 15 → delete + `Commit("한")`, 46 →
  delete + `Commit("그")`, 3 → delete + `Commit("글")`. The `ㄱ` of key r never reached the app, so
  key m's replacement deleted the committed `한`.
- A minimal Swift `NSTextInputClient` probe (`$T/probe.swift`) and TextEdit with the same key
  codes both produced `한글`. The OS sends, per key:
  `insertText("ㅎ", NSNotFound)`, `insertText("하", {0,1})`, `insertText("한", {0,1})`,
  `insertText("한", {0,1})` **then** `insertText("ㄱ", NSNotFound)`,
  `insertText("그", {1,1})`, `insertText("글", {1,1})`. Korean never uses marked text; it replaces
  the last UTF-16 unit with `replacementRange` and inserts the new jamo as the key's own text.
- The pinned `storytold/winit` rev `60d49bec0ab21a0f085dd0f89587771d42fdeda4`,
  `src/platform_impl/macos/view.rs`, `insert_text` / `key_down`: the `PlainInsert::KeyText` branch
  leaves the key's text to its `KeyboardInput`, but `key_down` drops that event when the same key
  press also committed (`committed_in_key_down`) or enabled IME. `ImeDocument` still counted the
  dropped text, so the next replacement deleted a character the app never received (the previous
  syllable). The same path also lost the first key's `ㅎ` after the first-key retry.

### Fix

- `Cargo.toml` (`[patch.crates-io]`): winit rev
  `60d49bec0ab21a0f085dd0f89587771d42fdeda4` → `3128e495b0e4096d03601afec165571a2478ab37`
  (HEAD of `storytold/winit` `craft/0.30.13`, 2026-12-26). `Cargo.lock` changes only the `winit`
  source line.
- That rev contains the W40 fixes: `ae9f7270` ("macOS: Apple Korean key text dropped by keyDown is
  committed": adds `deferred_key_text`, makes replacements delete only text that reached the app,
  and commits dropped key text at the end of `keyDown`) and `1aa823b8` ("a commit in the same key
  press follows the key's own text"), merged as PR #87 `3128e495`. The fork's own guard tests are in
  its `tests/ime_patches.rs`.
- Per AGENTS.md rule 10, a winit `rev` move is its own PR; it is left uncommitted here for the
  operator to split out (the regression test below is part of it or its own test PR, operator's
  choice).
- Regression test in this repo: `crates/ui-egui/src/canvas/tests.rs:4175`
  `apple_korean_replaces_the_last_syllable_without_losing_the_previous_one` — feeds the real
  Korean event stream through `ime_frame`:
  `[DeleteSurroundingBytes(3), Commit("한")]` → `한`, `[Commit("ㄱ")]` → `한ㄱ`,
  `[Delete(3), Commit("그")]` → `한그`, `[Delete(3), Commit("글")]` → `한글`; asserts
  `!tool_composing()`, one undo step per key press, and undo restores `한그` → `한ㄱ` → `한` → `""`.
  `cargo test -p designcraft-ui-egui --lib apple_korean` → 1 passed; `cargo fmt -p
  designcraft-ui-egui` run.

### Re-verification after the fix

Fresh frame/story 64/65, Korean 2-Set active, physical key codes `5 40 1 15 46 3`:

| Key | Story text |
|---|---|
| g (5) | `ㅎ` |
| k (40) | `하` |
| s (1) | `한` |
| r (15) | `한ㄱ` |
| m (46) | `한그` |
| f (3) | `한글` |
| Space | `한글 ` |

- Screenshots `ko_fixed_committed.png`, `ko_fixed_space.png`, `ko_fixed_jamo_space.png`,
  `ko_fixed_before_backspace.png`, `ko_fixed_after_backspace.png`.
- Single jamo: key 5 then Space → `"ㅎ "`.
- Keys `5 40 1 15` → `"한ㄱ"`, Backspace (51) → `"한"`.
- Undo from `"한글 "`: undo 1 → `한글`, undo 2 no-op, undo 3 → `한그`, undo 4 → `한ㄱ`, undo 5 →
  `한`, undo 6 no-op, undo 7 → `하`, undo 8 → `ㅎ`, undo 9 → `""` (frame creation). Redo twice
  restored `"한글 "`. (No-op steps are the replacement of a syllable by its identical committed
  form, which still journals one command per key press.)
- PASS.

### Other input methods after the winit bump (regression)

- Japanese (`com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese`): `keystroke "k"` → `k`,
  `"a"` → `か` preedit; Space → `か`; Return → committed `か` (non-empty). Screenshot
  `jp_regression_after_bump2.png`. PASS.
- Chinese (`com.apple.inputmethod.SCIM.ITABC`): `keystroke "ni"` → `ni`; `"hao"` → `ni hao`;
  Space → `你好`. Screenshot `zh_regression_after_bump.png`. PASS.

## Vietnamese (Telex) — PASS

Input source `com.apple.inputmethod.VietnameseIM.VietnameseTelex`, physical key codes.

- `t i e e n g s` (17 34 14 14 45 5 1): after `ti` → `ti`; after key 7 → `tiếng`
  (`vi_tieng_precommit.png`, `vi_tieng.png`); Space → `tiếng `.
- Fresh story `c h a o f` (8 4 0 31 3) → `chào` (`vi_chao.png`). PASS.

## Dead keys (ABC keyboard layout) — PASS

Input source `com.apple.keylayout.ABC`, physical key codes with Option.

- Option-e then e → `é`; Option-n then n → `éñ`; Option-u then u → `éñü`; Option-i then i →
  `éñüî`. Intermediate dead-key preedits `´`, `˜`, `¨`, `ˆ` were observed in the story before the
  vowel arrived. Screenshot `abc_deadkeys.png`. PASS.

## Synthetic `ui.ime` baseline — not exercised

Not run separately; the existing automated tests cover the synthetic `ui.ime` path.

## Notes and residual limitations

- Candidate/conversion windows were not captured in full-screen screenshots; preedit and commit
  were verified through `story.get` and in-app `ui.screenshot` PNGs.
- On the first macOS attempt with System Events `keystroke`, one short batch ("ni") was sent while
  Terminal was frontmost before the frontmost-process guard was added; harmless, no shell command
  ran.
- `keystroke` text bypasses IMK-extension IMEs (Korean, Vietnamese Telex); physical key codes were
  required. Japanese and Chinese worked with `keystroke`.
- macOS 27 `TISCopyCurrentKeyboardInputSource`/`TISSelectInputSource`: selection returns -50, so
  switching used the system ⌃⌥Space shortcut. `TISCreateInputSourceList(nil, true)` still reports
  `AinuIM.Ainu`, `Kotoeri.KanaTyping.Japanese` and `Kotoeri.RomajiTyping.Japanese` as enabled
  (`IsEnabled` property) after `TISDisableInputSource` returned `noErr`; they are absent from
  `com.apple.HIToolbox AppleEnabledInputSources` and from `TISCreateInputSourceList(nil, false)`,
  so the enabled set is back to the original six (macOS 27 stale property behaviour).
- During probing `LatinAmerican` was briefly disabled and then re-enabled; the final plist and
  enabled-source list contain it.

## Cleanup

- App instances started for verification were quit via `app.quit`; `pgrep` shows no
  `designcraft --sample --control 7979` process left.
- Current input source: `com.apple.keylayout.ABC`.
- Enabled sources (`AppleEnabledInputSources` plist and `TISCreateInputSourceList(nil, false)`):
  `ABC`, `com.apple.CharacterPaletteIM`, `LatinAmerican`, `com.apple.inputmethod.ironwood`
  (Dictation), `com.apple.PressAndHold`, `com.apple.inputmethod.EmojiFunctionRowItem` — the
  original six.
- Screenshots and logs remain in `$T` (`/private/var/folders/7x/9p9rhx710fvd718p0510qd2c0000gn/T/opencode/ime-verify`).
