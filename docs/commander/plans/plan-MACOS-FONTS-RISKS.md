# Plan: MACOS-FONTS-RISKS

- Date: 2026-12-27
- Host: macOS 27.3.1 (26C91), Apple M1 arm64
- Request: attend the residual risks from MACOS-FONTS-INSTALLED: transient CoreText list failure drops faces, rescan/reload vs lookup race, Font Book-disabled folder fonts still listed, automatic change detection not implemented, duplicate re-install with old file kept.
- Budget: estimate $0.80, cap $1.50 (budget agent GO, monthly remaining $4.08).

## Decisions

1. **Transient platform-list failure**: `platform_font_files` becomes `fn() -> Option<Vec<PathBuf>>`; macOS `available_font_files` returns `None` on descriptor `None`/panic. On `None`, the scan preserves the previous platform-listed catalog entries, visibility set and platform signature (no drops, no hidden fonts); `Some(vec![])` remains a successful empty list (font manager deactivated everything).
2. **CoreText visibility (disabled fonts)**: on macOS, a successful non-empty CoreText list is the complete lister. Catalog entries carry `platform` and `visible`; `FontDb` stores the canonical visible path set (`visible_paths`, `None` = all visible). `family_infos()` (the font-menu source) hides families with no visible face/catalog entry while lookups, `has_family`, `styles`, fallback and `families()` still resolve them. Empty list or failed list hides nothing and filters nothing (craft-libs complete-lister semantics). Visible candidate paths load first, so an active new file beats a disabled older copy of the same family/style. `reload_fonts` also drops loaded faces on hidden paths (reactivation/hidden lookups read them fresh) without adding them to `changed`.
3. **Concurrency**: a scan/reload mutex serializes `load_system_fonts`/`reload_fonts` (not held where lookups hold `sys`/`styles_tried`); a catalog publish gate (RwLock) serializes catalog publication with `load_cataloged`/`load_cataloged_style` (read lock from catalog snapshot through insert), so a lookup can't insert an old-catalog face after a reload dropped it. `system_fallback` old-snapshot path remains documented residual (it can call `load_cataloged` under `sys`).
4. **Automatic change detection**: `FontDb::fonts_changed()` cheap metadata check (scanned dir mtimes + catalog file stamps + installed files) and `FontDb::platform_fonts_changed()` (CoreText list signature); `Session::recompose_after_font_change()` shared by `font.reload` and the UI; desktop-only watcher thread in `ui-egui` (started from `apps/designcraft`) polling cheap changes every ~2 s and the platform list every ~60 s, then calling `reload_fonts` off-thread, bumping an epoch, waking the UI; `DesignApp::logic_tick` recomposes all docs and invalidates the Find/Replace Font cache when the epoch moves. `font.reload` command result/behavior unchanged.
5. **Duplicates with both files active**: visible preference resolves disabled-old/active-new; if both CoreText-listed and in folders, existing path precedence stays (documented residual).

## Tasks (disjoint, sequential where files overlap)

1. **general** — fonts crate: platform Option + failure preservation, visibility + family_infos + visible-first load + reload hidden drop, scan/gate locking, change stamps + `fonts_changed`/`platform_fonts_changed`, tests with red-before for at least hidden-font menu and failure preservation.
2. **general** — engine/ui/desktop: `Session::recompose_after_font_change`, `font.reload` uses it, `ui-egui` font watcher module + `DesignApp` epoch sync + Find Font cache invalidation, `apps/designcraft` starts watcher, tests for engine helper and any pure watcher check.
3. **reviewer** — adversarial review, especially deadlocks/lock order, visibility semantics, `font.reload` unchanged.
4. **verifier** — fonts, engine `cmd::fonts`, ui-egui relevant tests, fmt, clippy, `cargo xtask layers`, live desktop auto-reload probe if feasible.
5. **docs/state/budget** — update gaps/parity/ROADMAP/state/budget.

## Acceptance

- Transient CoreText failure keeps loaded/cataloged CoreText fonts and hides nothing.
- CoreText-unlisted folder fonts stay resolvable but out of font menus; active duplicate wins; tests.
- Concurrent reload/lookups serialized where practical; documented residual.
- Fonts added/edited/removed on disk appear/update without `font.reload` in the desktop app; `font.reload` contract unchanged.
