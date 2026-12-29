# Plan: MACOS-FONTS-INSTALLED

- Date: 2026-12-27
- Host: macOS 27.3.1 (26C91), Apple M1 arm64
- Request: close installed-font gaps that affect macOS: user font folders (#161, #110, #107) and change detection (#328).
- Budget: estimate $0.40, cap $3.00 (budget agent GO).

## Triage (verified on Apple Silicon)

- User font folders: headless CLI (`target/debug/designcraft-cli`) resolves `ABC Areal`
  (installed at `~/Library/Fonts/ABCAreal-Regular.ttf`) with `source: installed`, and PDF export
  embeds `ABCAreal-Regular`; `system_font_dirs` includes `~/Library/Fonts` via
  `craft_font_catalog::font_dirs`. No product defect reproduced.
- `font.reload` (#328): live desktop-app control channel with `CRAFT_FONT_STORE` in a temp
  directory: add + reload -> family found; edit + reload -> `changed: [path]`; remove + reload ->
  `changed: [path]` and family missing. `ReloadedFonts.changed` semantics work.
- Reproducible change-detection gap (scope: CoreText-visible fonts): `reload_fonts`
  (`crates/fonts/src/fontdb/system.rs:374-406`) only drops loaded faces whose file changed or is
  gone. A font listed by CoreText from outside the font folders (font manager folder) that is
  deactivated while its file stays on disk remains in `faces` and `has_family`/menus after reload.

## Tasks (disjoint)

1. **general** — fix + tests (`crates/fonts/src/fontdb/system.rs`,
   `crates/fonts/src/fontdb/tests/sysfonts.rs`):
   - `reload_fonts`: after rescan, drop installed faces whose path is no longer in the new catalog
     (deactivated CoreText/font-manager fonts); prune those `installed_files` entries. Keep
     `ReloadedFonts.changed` limited to files whose stamp changed or went missing, so `font.reload`
     result contract is unchanged. Update doc comments.
   - Tests: (a) platform-listed font whose path stays but lister stops naming it: reload drops the
     face, `changed` stays empty, reactivation reloads it (red before fix); (b) macOS user folder
     (`FontEnv { os: MacOs, root, home }`, `~/Library/Fonts`) fonts are found by name/style and
     reload detects edit (metrics change), removal, and reinstall under a new filename.
2. **reviewer** — check `font.reload` behavior unchanged (params, `{cataloged, changed}` shape,
   no undo, re-composition, stale faces dropped only when appropriate), test quality, minimal diff.
3. **verifier** — `cargo test -p designcraft-fonts`, clippy `-D warnings`, fmt check,
   `cargo xtask layers`; engine `cmd::fonts` if touched.
4. **docs** — update gap 6 / parity docs / ROADMAP with verified user-folder status, change
   detection (manual `font.reload` on request, drops deactivated fonts), residual automatic
   detection note; state.md at close.

## Acceptance

- Fonts in `~/Library/Fonts` found by family/style and used for layout/PDF export (verified).
- Change detection works for add/edit/remove/reinstall and for CoreText deactivation.
- `font.reload` behavior documented and unchanged.
