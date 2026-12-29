# Plan AUTOFLOW-PRIMARY

- Type: bugfix (macOS Apple Silicon only; code path shared, pure Rust)
- Intake: autoflow (`file.place {autoflow: true}`, `text.thread {autoflow: true}`, Smart Text Reflow) creates a new
  frame on a page that already has a primary text frame instead of flowing into that frame. Source of the request:
  docs/gaps.md gap 26 (lines 271-275), docs/target-app-parity.md:213; commit 2caa39e13 ("Autoflow: fill the pages
  that follow before adding pages at the end") added the following-pages loop without primary-frame detection.
- Observable result: placing/autoflowing a story on a page whose primary text frame is available fills the primary
  text frame and adds no duplicate overlapping frame; the primary story/thread stays the primary story.
- Model note: DesignCraft creates a document's primary text frames as per-document-page frames threaded into one
  story (`crates/doc/src/build.rs:255-277`, `settings.primary_story` `crates/doc/src/lib.rs:748`); parent spreads
  never hold primary frames and `page_of_item` has no parent page (`crates/doc/src/notes.rs:323`). "A page whose
  parent has a primary text frame" = a page that already carries a frame of the empty primary story.
- Hypothesis: `crates/engine/src/cmd/place_text.rs:751-761` (file.place always calls `add_text_frame`),
  `:441-452` (autoflow first-page columns), `:455-466` (following pages always `add_flow_frame`), `:604-614`
  (`add_flow_frame` always `d.add_text_frame`).

## Fix (one crate: designcraft-engine, files place_text.rs + place_text/tests.rs)

1. Helper `primary_frame_on_page(d, page) -> Option<ItemId>`: frame of `d.settings.primary_story` that is empty
   (`story.text.is_empty()`) and sits on that document page (`d.page_of_item(f) == Some(page)`).
2. `place_text`: when `autoflow_on && frame.is_none() && rect.is_none()`, use the target page's primary frame as
   `fid` instead of creating a new frame; if it is not the first frame of its thread, split at the previous frame
   (`unthread_after`) so the text starts on the target page and set `settings.primary_story` to the surviving tail.
3. `autoflow`:
   - first-page block: if the last frame's page has an available primary frame not already in `sid`'s frames, thread
     `last` into it (`d.thread`) and continue (pulls the primary chain from that frame on; frames before it split off
     as an empty story, `settings.primary_story` remaps via `remap_thread_story_refs`).
   - following-pages loop: on a page with an available primary frame not in the story, thread `prev` into it, count
     the pulled frames against `left`, advance `following` past the last page now in the story; otherwise keep the
     existing column-frame path. Never push pre-existing primary frames into `made` (cleanup would delete them).
   - added pages for the primary story keep the primary frame shape (one live-area frame, page columns copied):
     `is_primary_story = settings.primary_story == Some(sid)` feeds `vertical` and `Flow.primary` for
     `add_flow_pages`, while autoflow's own `primary` argument keeps its Smart Text Reflow control semantics.
4. Regression test (`crates/engine/src/cmd/place_text/tests.rs`): new doc 3 pages `primaryTextFrame: true`, record
   the primary story frames; `file.place {autoflow: true}` long text on page 1; assert story frames == recorded
   primary frames, `pagesAdded == 0`, no extra items on spreads, no overset. Must fail before the fix (duplicate
   frames) and pass after. Optional second test: `text.thread {autoflow: true}` from a user frame on page 1 uses
   the primary frames of following pages.

## Delegation (disjoint)

- Task A general: implement + regression test (place_text.rs, place_text/tests.rs), clippy + fmt on
  designcraft-engine, prove red→green. Effort high.
- Task B reviewer: adversarial review of `git diff`, check manual threading (`text.thread` without autoflow,
  `check_thread`), primary frame creation (`file.new primaryTextFrame`, `object.primaryTextFrame`, Smart Text
  Reflow), cleanup of empty frames, story merge/primary_story remap. PASS/FAIL with file:line.
- Task C verifier: `cargo test -p designcraft-engine --lib place_text::reflow_tests`, `--lib place_text::tests`,
  `cargo test -p designcraft-engine --test primary_reflow`, `cargo xtask layers`, `cargo xtask ci`. Summaries only.

## Budget

- Estimate $0.15, cap $0.30; budget check WARN (30d $9.33/10.00, today $0.20). Keep outputs truncated.
