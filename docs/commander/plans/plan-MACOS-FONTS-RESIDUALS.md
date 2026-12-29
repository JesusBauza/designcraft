# Plan: MACOS-FONTS-RESIDUALS

- Date: 2026-12-27
- Host: macOS 27.3.1 (26C91), Apple M1 arm64
- Request: attend the residual risks of MACOS-FONTS-RISKS.
- Budget: estimate $0.50, cap $1.20 (budget agent requested).

## Scope (actionable residuals)

1. **`fonts_changed` lock-across-I/O**: `change_stamp` becomes `Mutex<Option<Arc<ChangeStamp>>>` (snapshot Arc, metadata outside locks); `installed_files` snapshot to a small Vec (loaded fonts only) then stat outside locks.
2. **Hidden loaded faces canonicalize fallback**: `VisiblePaths` also stores `hidden` raw catalog paths; `contains` = raw visible -> true, raw hidden -> false, else canonical fallback (no per-query syscall for loaded hidden faces).
3. **`reload_fonts` post-scan snapshot race**: take `catalog_gate.write()` around the post-scan catalog/visible snapshot + `installed_files` prune + face drop (scan already published before; no gate held across `load_system_fonts_locked`). `system_fallback` old snapshot remains documented residual (lock-order hazard if gated).
4. **Catalog file-stamp 8192 cap**: remove truncation (dedup all catalog paths; loaded files still also checked via `installed_files`).
5. **Font-menu caches after automatic reload**: include `font_watch::reloaded_epoch()` in `font_meta`/`font_preview` keys and reset `Kinds` cache when scope or epoch changes; thread-safe epoch in read_kinds loops.
6. **UI fallback faces after automatic reload**: `SYSTEM_FACES` becomes a reloadable `RwLock<Option<Vec<SystemFont>>>` with `AtomicBool` reading guard and `theme::invalidate_installed_ui_fonts()`; `sync_reloaded_fonts_to` invalidates and sets `fonts_system=false` so the existing 250 ms retry re-reads and reinstalls UI fonts.
7. **Test gap**: mixed-family test asserts `has_style`/`traits_of` for hidden Black.

## Residuals left intentionally documented

- `system_fallback` ungated old-catalog snapshot (documented).
- Both-visible duplicate family/style files keep path precedence (existing behavior; visible copy still wins over hidden).
- Font Book-disabled folder fonts still resolve by name (hidden from menus) — craft-libs semantics.
- Automatic detection is desktop-only; headless uses `font.reload`; Windows font-service activation is out of scope.

## Tasks

1. **general** — fonts crate: items 1, 2, 3, 4, 7 + tests; gates fonts.
2. **general** — ui-egui: items 5, 6; gates font_menu/font_watch/theme targeted tests, fmt/clippy/ui check + wasm.
3. **reviewer** — adversarial review (lock order/Acquire, hidden raw set, UI caches/theme refresh).
4. **verifier** — fonts/engine/ui tests, fmt, clippy, wasm check, layers; live auto-reload probe.
5. **docs/state/budget**.
