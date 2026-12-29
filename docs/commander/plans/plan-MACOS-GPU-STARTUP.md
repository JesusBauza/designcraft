# Plan MACOS-GPU-STARTUP

Date: 2026-12-27 · Host: macOS 27.3.1 (26C91), Apple M1 (arm64) · Budget: estimate $0.30, cap $0.50 (budget agent: GO)

## Intake

- Type: bugfix / triage batch (macOS startup and GPU-related crashes).
- Observable result: each listed issue is either reproduced and fixed on Apple Silicon, or shown not reproducible there with evidence; no Windows/Linux-only code changed; fallback path tested.

## Issue triage (tracker state, 2026-12-27)

| Issue | State | Tracker platform | macOS Apple Silicon scope |
|---|---|---|---|
| #90 blank/frozen canvas after graphics loss (web) | OPEN | macOS 26.5.2 arm64 browser build (Chrome/WebKit WebGPU, Firefox WebGL2) | YES — fix landed on main 2026-10-11 (`227ffecd6` WEB1, ancestor of HEAD); verify |
| #273 launch failure | CLOSED | Windows 11 Enterprise | NO — Windows launch; reporter confirmed 0.6.0 works |
| #220 "doesn't open" | CLOSED | Windows 11 MSI/portable | NO — duplicate of #167 (Intel Vulkan `igvk64.dll` / DX12 workaround) |
| #192 "doesn't load at all" | CLOSED | Windows 10 LTSC x64 portable | NO — duplicate of #167 (`igvk64.dll` access violation) |
| #166 "." | CLOSED | no content | NO — no reproducible description |
| #334 Metal device lost | CLOSED | macOS 15.7 **Intel x86_64** Intel Iris Pro | NO — Intel-only; first part (VALIDATION_INDIRECT_CALL) already mitigated in `gpu.rs:118-124`; second (`-std=metal3.2`) is upstream wgpu-hal (gfx-rs/wgpu#10687), not reachable on Apple Silicon |
| #167 AMD OpenGL crash | CLOSED | Windows (`atio6axx.dll`) | OUT OF SCOPE per request (Windows-only; DX12-first fix in `backend.rs:100-108`) |

## Reconnaissance (explore, file:line)

- Backend chosen before window: `Fallback::begin` (`apps/designcraft/src/gpu/backend.rs:236-277`), wired `apps/designcraft/src/main.rs:616-643`; `gpu.json` read/write `backend.rs:179-203`.
- Adapter order: `gpu.rs:299-317`; selector/log `gpu.rs:626-672`; macOS `AUTOMATIC=LowPower` (`gpu.rs:99`), `display_gpus()` empty on macOS (`gpu.rs:181-194`), Metal keys `Metal:<name>` (`gpu.rs:276-286`).
- Retry: `finish` (`gpu.rs:712-753`), `next_start` (`gpu.rs:785-811`), `restart` `--gpu-skip` (`gpu.rs:819-837`), `RETRIED`/`retry_skip`/`retries_without_the_record` (`gpu.rs:759-772`), first-frame hang watch (`gpu.rs:514-609`). macOS candidates `[Metal]` (`backend.rs:100-108`); `next_after` returns `None` on macOS (`backend.rs:301-304`, tested `backend.rs:530`).
- Logging: `main.rs:563,584-590`, `gpu.rs:655,667,659,741,751,578-595`, `main.rs:693-701,829`, `logging.rs:28-36,248-257`.
- Tests: `apps/designcraft/src/gpu/tests.rs` (adapter order, software-last, skip list, retry guard, #334 flag, finish), `apps/designcraft/src/gpu/backend.rs:385-675` (record lifecycle, macOS single-candidate candidate tests).
- Web #90: WebGPU `set_device_lost_callback` (`apps/designcraft-web/src/web.rs:78-81`; wgpu web backend hooks `device.lost` directly, `wgpu-30.0.1/src/backend/webgpu.rs:2622-2638`), WebGL `webglcontextlost` (`web.rs:330-338`), DOM alertdialog panel (`web.rs:183-264`), editor stop (`graphics.rs:23-25`, `web.rs:472,522,541`), recovery snapshots/downloads (`graphics.rs:47-53`, `web.rs:349-398`), tests `graphics.rs:55-162`.
- Windows/Linux-only code not to touch: `gpu.rs:208-243` (`EnumDisplayDevices`, `pci_ids`), `gpu.rs:247-268` (sysfs), `gpu.rs:182-189` cfg arms, `gpu.rs:616-619` `TerminateProcess`, `backend.rs:101-108,208` Windows backend order/#167 exclusion, `main.rs:649-655` X11, `main.rs:555-560` Windows updater.

## Host verification (macOS 27.3.1, Apple M1 arm64)

1. Clean launch (`target/debug/designcraft --sample --control 7979`, isolated `DESIGNCRAFT_CONFIG_DIR`): logs
   `graphics: Metal`, `graphics adapters: Apple M1 (Metal, IntegratedGpu, Metal:Apple M1)`,
   `drawing on Apple M1 (Metal, IntegratedGpu): power preference LowPower`, `graphics: Apple M1 on Metal ...`;
   `ui.screenshot` 2880×1800; `gpu.json` has `trying: null`; `app.quit` exits cleanly.
2. `--gpu-skip=Metal:Apple M1` (sole adapter left out): exits 1 with logged
   `graphics adapters: Apple M1 (... failed before)` and
   `DesignCraft stopped: WGPU error: Adapter selection failed: no graphics adapter can show the window ... (to choose a graphics adapter or backend, see ...)`.
   Record left with `trying: "metal"`.
3. Stale `gpu.json` `{version 0.23.0, trying: "metal"}` (killed start): app starts on Metal, presents frame, `gpu.json` back to `trying: null`.
4. `cargo test -p designcraft`: 138 passed (`gpu::` 46 passed); `cargo test -p designcraft-web`: 11 passed (graphics 4).
5. `cargo xtask layers`: OK, 21 crates.

## Tasks

1. explore — done (above).
2. general — no production fix needed on Apple Silicon: #90's fix is already on main; verify in browser if the wasm build works, else document unit-test/manual evidence. #273/#220/#192/#166/#334/#167 documented not reproducible / out of scope.
3. reviewer — verify fallback path (in progress).
4. verifier — run gpu/web tests, clippy/fmt where relevant, `cargo xtask layers`, `cargo xtask ci`.

## Review findings and fixes

- Reviewer cycle 1: FAIL — major: `in_graphics_stack` (`gpu.rs:698-701`) missed the egui-wgpu git-checkout
  directory (`egui-wgpu`, no version suffix), so startup panics inside egui-wgpu were treated as app bugs
  and skipped adapter/backend fallback; minor: `web.rs:79` used `rs.device.set_device_lost_callback`,
  which bypasses egui-wgpu's `RenderState::is_device_lost` tracking on wgpu-core/WebGL2.
- Fixes (general subagent, minimal diff):
  - `apps/designcraft/src/gpu.rs:700` — `in_graphics_stack` also matches `dir == "egui-wgpu"`.
  - `apps/designcraft/src/gpu/tests.rs:555-565` — added git-checkout and relative `crates/egui-wgpu/...`
    positive paths and a negative `apps/designcraft-web/src/web.rs`.
  - `apps/designcraft-web/src/web.rs:79` — `rs.set_device_lost_callback(...)` (wrapper keeps `is_device_lost`).
- Reviewer cycle 2: PASS (no findings).
- Remaining reviewer minors/info not changed (out of minimal scope): terminal `finish` leaves
  `trying` in `gpu.json` (benign on macOS single candidate; real only Windows/Linux); webglcontextlost
  listener has no `isContextLost()` re-check; `--gpu-skip=Metal` backend name alone is ignored by
  `choose` fail-open; README help does not mention `--gpu-skip`.

## Live #90 verification on Apple Silicon (2026-12-27, headless Chromium 1255)

- Built `designcraft-web` for wasm32 (debug) + wasm-bindgen 0.2.129 `--target web`, served locally.
- WebGL2 (`?webgl&sample`, `WEBGL_lose_context.loseContext()`): backend `Gl`; panel shown
  `Graphics connection lost` / `The browser lost the WebGL graphics context.`; canvas hidden + inert,
  focus on panel; `Save a Copy: Quarterly — Spring Issue` button download produced a valid 409,015-byte
  `.designcraft` zip (5 entries, `document.json` 18 stories, 2 PNG assets); status announced download.
- WebGPU (`?sample`, instrumented `requestDevice`, `device.destroy()` on the app's captured device):
  backend `BrowserWebGpu`, 1 device captured; panel shown `Device loss (Destroyed): Device was destroyed.`;
  same canvas hidden/inert/focus and valid 409,015-byte recovery download.
- Live bundle was built just before the one-line `rs.set_device_lost_callback` change (same callback path);
  wasm32 `cargo check -p designcraft-web` after the change passed.

## Gates (verifier)

- `cargo test -p designcraft`: 138 passed, 0 failed (46 `gpu::`).
- `cargo test -p designcraft-web`: 11 passed, 0 failed (4 graphics).
- `cargo fmt --all -- --check`: clean.
- `cargo clippy -p designcraft -p designcraft-web --all-targets -- -D warnings`: clean.
- `cargo xtask layers`: OK, 21 crates.
- `cargo xtask ci`: fmt/pdf-deps/clippy OK; test step fails only on known pre-existing
  `crates/engine/src/tests.rs:2686` `tests::free_transform_scales_with_contents_rotates_reflects_shears_and_moves`
  (`2296 passed; 1 failed; 2 ignored`); later steps skipped. No failure tied to changed files.

## Cost log

- baseline: today $0.11 / 30-day $10.53 at budget check (agent: GO)
- close: today $0.26 (task delta ~$0.15), 30-day $10.68
- result: PASS with pre-existing CI failure
