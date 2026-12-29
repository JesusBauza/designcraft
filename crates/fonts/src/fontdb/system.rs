#[cfg(not(target_arch = "wasm32"))]
use super::db::NEXT_SCOPE;
use super::face::FontFace;
#[cfg(not(target_arch = "wasm32"))]
use super::face::{
    DocumentFonts, FontBytes, FontSource, MAX_DOCUMENT_FONT_BYTES, MAX_DOCUMENT_FONT_FILES, MAX_DOCUMENT_FONTS_TOTAL, enumerate_faces, make_face,
};
#[cfg(not(target_arch = "wasm32"))]
use super::fallback::SYSTEM_FALLBACKS;
#[cfg(not(target_arch = "wasm32"))]
use super::names::{aliases, face_names, in_catalog_family, name, norm, norm_chars, wws_names};
#[cfg(not(target_arch = "wasm32"))]
use super::{Arc, FontGroup, MetadataProvider, Ordering, PoisonError, StringId};
use super::{FontDb, ScopedFonts};

impl FontFace {
    /// When the font file was added (created, else last modified): the font menus' Show Recently
    /// Added. `None` for fonts without a file.
    pub fn added(&self) -> Option<std::time::SystemTime> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let meta = std::fs::metadata(self.source.path()?).ok()?;
            meta.created().or_else(|_| meta.modified()).ok()
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }
}

/// A font file's length and modification time.
#[cfg(not(target_arch = "wasm32"))]
pub(super) type FileStamp = (u64, Option<std::time::SystemTime>);

#[cfg(not(target_arch = "wasm32"))]
fn file_stamp(path: &std::path::Path) -> Option<FileStamp> {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()))
}

/// `p` canonicalized, or as written when it can't be (gone, unreadable).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn canonical_or_raw(p: &std::path::Path) -> std::path::PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

/// The paths visible in the font menus when the platform's complete font list filters the scan.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
pub(super) struct VisiblePaths {
    /// The canonical paths the platform's complete list names.
    pub(super) canonical: std::collections::HashSet<std::path::PathBuf>,
    /// Every catalog path whose entry is marked visible (folder-walk raw paths and platform-listed
    /// paths), so a loaded face on one needs no canonicalize syscall.
    pub(super) raw: std::collections::HashSet<std::path::PathBuf>,
    /// Every catalog path whose entry is marked hidden (known paths kept hidden by a failed list
    /// included), so a loaded hidden face needs no canonicalize syscall either.
    pub(super) hidden: std::collections::HashSet<std::path::PathBuf>,
}

#[cfg(not(target_arch = "wasm32"))]
impl VisiblePaths {
    /// Is `p` one of the visible paths? Checks the raw visible and hidden catalog paths first,
    /// then canonicalizes `p` (falling back to it as written).
    pub(super) fn contains(&self, p: &std::path::Path) -> bool {
        if self.raw.contains(p) {
            return true;
        }
        if self.hidden.contains(p) {
            return false;
        }
        self.canonical.contains(&canonical_or_raw(p))
    }
}

/// What the last scan saw on disk, compared cheaply by [`FontDb::fonts_changed`] and
/// [`FontDb::platform_fonts_changed`].
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
pub(super) struct ChangeStamp {
    /// Every directory the walk visited (missing configured folders too) and its modified time.
    pub(super) dirs: Vec<(std::path::PathBuf, Option<std::time::SystemTime>)>,
    /// Every cataloged file and its stamp (`None` when the file is missing, so its appearance is
    /// noticed).
    pub(super) files: Vec<(std::path::PathBuf, Option<FileStamp>)>,
    /// Sorted, deduplicated platform list of the last successful scan; `None` before one.
    pub(super) platform: Option<Vec<std::path::PathBuf>>,
}

/// The code points any face of a font file maps, as sorted inclusive ranges.
#[cfg(not(target_arch = "wasm32"))]
fn coverage_ranges(data: &[u8]) -> Vec<(u32, u32)> {
    // One bit per code point: memory stays fixed however many faces (or named instances of one face) map however much.
    let mut bits = vec![0u64; 0x110000 / 64];
    let mut last = None;
    for (i, _, _, _) in enumerate_faces(data) {
        if last.replace(i) == Some(i) {
            continue;
        }
        if let Ok(f) = skrifa::FontRef::from_index(data, i) {
            for (cp, _) in f.charmap().mappings() {
                if let Some(w) = bits.get_mut((cp / 64) as usize) {
                    *w |= 1u64 << (cp % 64);
                }
            }
        }
    }
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (wi, &w) in bits.iter().enumerate() {
        if w == 0 {
            continue;
        }
        for b in 0..64u32 {
            if (w >> b) & 1 == 0 {
                continue;
            }
            let cp = wi as u32 * 64 + b;
            match out.last_mut() {
                Some(last) if last.1 + 1 == cp => last.1 = cp,
                _ => out.push((cp, cp)),
            }
        }
    }
    out
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod coverage_tests {
    #[test]
    fn coverage_ranges_match_the_charmap() {
        let data = include_bytes!("../../../../assets/fonts/SourceSans3-Regular.ttf");
        let ranges = super::coverage_ranges(data);
        let f = skrifa::FontRef::new(data).unwrap();
        use skrifa::MetadataProvider as _;
        let in_ranges = |c: char| ranges.iter().any(|&(lo, hi)| (lo..=hi).contains(&u32::from(c)));
        assert!(in_ranges('a') && !in_ranges('\u{10FFFE}'));
        for c in ['a', 'Z', 'é', '\u{4E2D}', '\u{1F600}'] {
            assert_eq!(in_ranges(c), f.charmap().map(c).is_some(), "{c:?}");
        }
        assert!(ranges.windows(2).all(|w| w[0].1 + 1 < w[1].0), "sorted and merged");
    }
}

/// What [`FontDb::reload_fonts`] did: the faces cataloged by the rescan, and the installed font
/// files that changed or were removed since they were read (their faces are read again, from the
/// new file, the next time they are looked up).
#[derive(Debug, Default, PartialEq)]
pub struct ReloadedFonts {
    pub cataloged: usize,
    pub changed: Vec<std::path::PathBuf>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug)]
pub(super) struct CatalogEntry {
    pub(super) family: String,
    pub(super) style: String,
    pub(super) wws: Option<(String, String)>,
    path: std::path::PathBuf,
    /// The font menu group and native family name, read by the scan.
    pub(super) group: FontGroup,
    pub(super) native: Option<String>,
    pub(super) aliases: Vec<String>,
    pub(super) postscript: Option<String>,
    /// Added from the platform's list outside the folder walk (kept on a list failure).
    pub(super) platform: bool,
    /// Listed in the platform's complete visible set (or nothing is filtered).
    pub(super) visible: bool,
}

/// What the scan reads of one face in a font file: its names and font menu group.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ScannedFace {
    pub(super) family: String,
    pub(super) style: String,
    wws: Option<(String, String)>,
    group: FontGroup,
    native: Option<String>,
    aliases: Vec<String>,
    postscript: Option<String>,
}

/// The tables glyph outlines are drawn from.
#[cfg(not(target_arch = "wasm32"))]
const OUTLINE_TABLES: [&[u8; 4]; 4] = [b"glyf", b"CFF ", b"CFF2", b"VARC"];

/// The names and font menu group of every face in the font file at `path`, reading only its table
/// directories and the tables that name and classify it (`name`, `OS/2`, `meta`; `cmap` only for a
/// font that declares no language or code page): a scan opens hundreds of font files, many of them
/// megabytes long. A variable font is cataloged under its default style; its named instances
/// appear once it loads. Faces without glyph outlines (none of [`OUTLINE_TABLES`]) are left out.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn file_face_names(path: &std::path::Path) -> Vec<ScannedFace> {
    use std::io::{Read, Seek, SeekFrom};
    /// Caps on what a (possibly damaged) file can make the scan read.
    const MAX_FACES: u32 = 256;
    const MAX_NAME_TABLE: u32 = 1 << 20;
    const MAX_SMALL_TABLE: u32 = 64 << 10;
    const MAX_CMAP: u32 = 4 << 20;
    let Ok(mut file) = std::fs::File::open(path) else { return vec![] };
    let mut read_at = |offset: u64, len: usize| -> Option<Vec<u8>> {
        let mut buf = vec![0; len];
        file.seek(SeekFrom::Start(offset)).ok()?;
        file.read_exact(&mut buf).ok()?;
        Some(buf)
    };
    let be32 = |b: &[u8], at: usize| b.get(at..at + 4).and_then(|s| s.try_into().ok()).map(u32::from_be_bytes);
    let Some(head) = read_at(0, 12) else { return vec![] };
    // A collection lists where each face's table directory starts.
    let starts: Vec<u32> = if head.starts_with(b"ttcf") {
        let n = be32(&head, 8).unwrap_or(0).min(MAX_FACES) as usize;
        read_at(12, n * 4).map(|b| b.as_chunks::<4>().0.iter().map(|c| u32::from_be_bytes(*c)).collect()).unwrap_or_default()
    } else {
        vec![0]
    };
    starts
        .into_iter()
        .filter_map(|start| {
            let dir = read_at(start.into(), 12)?;
            let tables = u16::from_be_bytes(dir.get(4..6)?.try_into().ok()?) as usize;
            let records = read_at(u64::from(start) + 12, tables * 16)?;
            // Faces drawn from other tables (Apple's `hvgl`, bitmaps) would draw nothing.
            if !records.as_chunks::<16>().0.iter().any(|r| OUTLINE_TABLES.iter().any(|t| r.starts_with(*t))) {
                return None;
            }
            // Table `tag`, unless missing or over `max` bytes.
            let mut table = |tag: &[u8; 4], max: u32| -> Option<([u8; 4], Vec<u8>)> {
                let rec = records.as_chunks::<16>().0.iter().find(|r| r.starts_with(tag))?;
                let (offset, len) = (be32(rec, 8)?, be32(rec, 12)?);
                if len > max {
                    return None;
                }
                Some((*tag, read_at(offset.into(), len as usize)?))
            };
            // A font holding just these tables, to read them as the font itself would.
            let mut found = vec![table(b"name", MAX_NAME_TABLE)?];
            found.extend(table(b"OS/2", MAX_SMALL_TABLE));
            found.extend(table(b"meta", MAX_SMALL_TABLE));
            let font = crate::group::sfnt(found.clone())?;
            let f = skrifa::FontRef::new(&font).ok()?;
            let (family, style) = face_names(&f)?;
            let (group, native) = match crate::group::declared_group(&f, &family) {
                Some(g) => (g, crate::group::classify(&f, &family).1),
                None => {
                    found.extend(table(b"cmap", MAX_CMAP));
                    let font = crate::group::sfnt(found)?;
                    crate::group::classify(&skrifa::FontRef::new(&font).ok()?, &family)
                }
            };
            let postscript = name(&f, &[StringId::POSTSCRIPT_NAME]);
            let wws = wws_names(&f, &family, &style);
            Some(ScannedFace {
                family,
                style,
                wws,
                group,
                native,
                aliases: aliases(&f, &[StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME]),
                postscript,
            })
        })
        .collect()
}

/// Whether a font file lies inside an application bundle (Microsoft Office's `DFonts`): fonts an
/// application ships for itself are not installed, so they come after installed ones.
#[cfg(not(target_arch = "wasm32"))]
fn bundled_in_app(path: &std::path::Path) -> bool {
    path.components().any(|c| c.as_os_str().to_str().is_some_and(|s| s.to_ascii_lowercase().ends_with(".app")))
}

/// The order font files are tried in when several hold the same family and style, or cover the
/// same character: installed fonts first, then fonts bundled in applications, each by path.
#[cfg(not(target_arch = "wasm32"))]
fn by_precedence(a: &std::path::Path, b: &std::path::Path) -> std::cmp::Ordering {
    bundled_in_app(a).cmp(&bundled_in_app(b)).then_with(|| a.cmp(b))
}

/// The font folders [`FontDb::global`] scans: craft-font-catalog's `font_dirs` for the platform
/// (on Linux and the BSDs also the Flatpak host folders, `~/.local/share/fonts`,
/// `$XDG_DATA_DIRS/*/fonts` and fontconfig's `<dir>` entries), the suite's font store, and on
/// macOS the Microsoft Office app fonts folder, which the shared list does not have. Fonts the
/// system's font lookup lists on Linux are not read. The font files the platform lists outside
/// these folders (macOS, Windows) are read by the scan too, see [`platform_font_files`]. Empty
/// on wasm.
pub fn system_font_dirs() -> Vec<std::path::PathBuf> {
    #[cfg(target_arch = "wasm32")]
    return Vec::new();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut dirs = font_dirs_in(&craft_font_catalog::FontEnv::from_process(), std::env::var_os("HOST_XDG_DATA_HOME").map(Into::into));
        // Microsoft Office bundles its fonts (Calibri, Cambria, …) inside each app on macOS; read
        // them in place from the first installed one (they share the same set).
        if cfg!(target_os = "macos") {
            let office = ["Microsoft Word", "Microsoft Excel", "Microsoft PowerPoint", "Microsoft Outlook"]
                .iter()
                .map(|app| std::path::PathBuf::from(format!("/Applications/{app}.app/Contents/Resources/DFonts")))
                .find(|p| p.is_dir());
            dirs.extend(office);
        }
        dirs
    }
}

/// The font folders and the font store of the system `env` describes. In a Flatpak also the
/// host's font store: the sandbox's `XDG_DATA_HOME` is the app's own, and the host's store is
/// mounted at its host path (under `host_data_home`, the sandbox's `HOST_XDG_DATA_HOME`, else
/// `~/.local/share`). A `CRAFT_FONT_STORE` replaces both.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn font_dirs_in(env: &craft_font_catalog::FontEnv, host_data_home: Option<std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    let mut dirs = craft_font_catalog::font_dirs(env);
    dirs.extend(craft_font_catalog::font_store_dir(env));
    if env.flatpak && env.os == craft_font_catalog::Os::Unix && env.font_store.is_none() {
        let data = host_data_home.filter(|p| p.is_absolute()).or_else(|| env.home.as_ref().map(|h| h.join(".local/share")));
        if let Some(store) = data.map(|d| d.join("craft-fonts"))
            && !dirs.contains(&store)
        {
            dirs.push(store);
        }
    }
    dirs
}

#[cfg(windows)]
pub(super) fn platform_font_files() -> Option<Vec<std::path::PathBuf>> {
    // Asked again on every scan, so a rescan finds fonts a font service loaded since.
    Some(craft_font_catalog::listed_font_files(true))
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(super) fn platform_font_files() -> Option<Vec<std::path::PathBuf>> {
    Some(Vec::new())
}

/// Is a successful, non-empty platform list the complete list of visible fonts, filtering the
/// catalog (macOS CoreText, where Font Book-disabled fonts are absent)? No elsewhere.
#[cfg(not(target_arch = "wasm32"))]
fn platform_list_is_complete() -> bool {
    cfg!(target_os = "macos")
}

/// The files in `listed` that aren't in `scanned` (canonical paths), each once and added to
/// `scanned`; paths that don't lead to a file (gone, unreadable folder) and files under one of
/// the `skipped` folders (canonical paths) are left out.
#[cfg(not(target_arch = "wasm32"))]
fn unscanned_font_files(
    listed: Vec<std::path::PathBuf>,
    scanned: &mut std::collections::HashSet<std::path::PathBuf>,
    skipped: &[std::path::PathBuf],
) -> Vec<std::path::PathBuf> {
    listed
        .into_iter()
        .filter(|p| {
            let Ok(canonical) = std::fs::canonicalize(p) else { return false };
            canonical.is_file() && !skipped.iter().any(|s| canonical.starts_with(s)) && scanned.insert(canonical)
        })
        .collect()
}

/// Sort candidate font paths so visible ones come first, then by [`by_precedence`]; duplicates
/// removed. With nothing filtered (`visible` is `None`) the order is [`by_precedence`] alone.
#[cfg(not(target_arch = "wasm32"))]
fn visible_first(paths: Vec<std::path::PathBuf>, visible: Option<&VisiblePaths>) -> Vec<std::path::PathBuf> {
    let mut keyed: Vec<(bool, std::path::PathBuf)> = paths.into_iter().map(|p| (visible.is_none_or(|set| set.contains(&p)), p)).collect();
    keyed.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| by_precedence(&a.1, &b.1)));
    keyed.dedup_by(|a, b| a.1 == b.1);
    keyed.into_iter().map(|(_, p)| p).collect()
}

/// A catalog entry's identity, so a failed list's preserved platform entries don't duplicate a
/// folder-walk entry.
#[cfg(not(target_arch = "wasm32"))]
fn entry_key(e: &CatalogEntry) -> (std::path::PathBuf, String, String) {
    (canonical_or_raw(&e.path), e.family.to_lowercase(), e.style.to_lowercase())
}

/// Record a directory the walk visits with its modified time (none when missing), once.
#[cfg(not(target_arch = "wasm32"))]
fn record_dir(
    dirs: &mut Vec<(std::path::PathBuf, Option<std::time::SystemTime>)>,
    seen: &mut std::collections::HashSet<std::path::PathBuf>,
    d: &std::path::Path,
) {
    if seen.insert(d.to_path_buf()) {
        let modified = std::fs::metadata(d).ok().and_then(|m| m.modified().ok());
        dirs.push((d.to_path_buf(), modified));
    }
}

impl FontDb {
    /// Run a test while initial catalog publication is held, then publish the real catalog
    /// scanned from `font_dirs`. Returns `None` if this database was already cataloged.
    #[cfg(all(feature = "testing", not(target_arch = "wasm32")))]
    pub fn during_initial_catalog<T>(&self, font_dirs: Vec<std::path::PathBuf>, during: impl FnOnce() -> T) -> Option<T> {
        let mut result = None;
        self.cataloged.get_or_init(|| {
            result = Some(during());
            let source = FontDb::with_font_dirs(font_dirs);
            source.ensure_catalog();
            *self.catalog.write().unwrap_or_else(PoisonError::into_inner) = source.catalog.read().unwrap_or_else(PoisonError::into_inner).clone();
        });
        result
    }

    /// Catalog the installed fonts unless that has been done: the first caller scans the font
    /// folders, any other waits for that scan to finish.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn ensure_catalog(&self) {
        self.cataloged.get_or_init(|| {
            self.scan_font_dirs();
        });
    }

    /// Whether the installed fonts are cataloged: a lookup by family name won't wait for the
    /// scan (always true on wasm, which has none). See [`FontDb::scan_in_background`].
    pub fn system_fonts_cataloged(&self) -> bool {
        #[cfg(target_arch = "wasm32")]
        return true;
        #[cfg(not(target_arch = "wasm32"))]
        self.cataloged.get().is_some()
    }

    /// Catalog the installed fonts on a background thread, so the first lookup by family name
    /// (opening a file, the font menus) doesn't wait for the scan. A no-op once they are
    /// cataloged, and on wasm.
    pub fn scan_in_background(&'static self) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.cataloged.get().is_none() {
            // A failed spawn leaves the scan to the first lookup that needs it.
            let _ = std::thread::Builder::new().name("font-scan".into()).spawn(move || self.ensure_catalog());
        }
    }

    /// Scan the font folders again (fonts installed or removed since), cataloging the faces
    /// found (native only). Font data is loaded when a cataloged family is first resolved.
    /// Returns the number of faces cataloged.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_system_fonts(&self) -> usize {
        let _scan = self.scan_lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.load_system_fonts_locked()
    }

    /// [`FontDb::load_system_fonts`] under the caller's `scan_lock`: scans and resets fallback
    /// state (never takes `scan_lock` itself).
    #[cfg(not(target_arch = "wasm32"))]
    fn load_system_fonts_locked(&self) -> usize {
        // The first scan, or a rescan once it is done (never both at once).
        let mut first = None;
        self.cataloged.get_or_init(|| first = Some(self.scan_font_dirs()));
        let count = first.unwrap_or_else(|| self.scan_font_dirs());
        // Retry characters and CJK chain families that newly installed fonts can now cover.
        // Reset outside scan_font_dirs: a chain lookup can hold sys during the initial scan.
        let mut sys = self.sys.lock().unwrap_or_else(PoisonError::into_inner);
        sys.generation = sys.generation.wrapping_add(1);
        sys.misses.clear();
        sys.chain_tried.clear();
        sys.coverage.clear();
        sys.coverage_ranges = 0;
        drop(sys);
        // Styles installed since their family was loaded can now be found (#2617).
        self.styles_tried.write().unwrap_or_else(PoisonError::into_inner).clear();
        count
    }

    /// Fonts installed, changed or removed since they were read (#328): scan the font folders
    /// again (see [`FontDb::load_system_fonts`]), then let go of the shared faces whose installed
    /// file changed (length or modification time), is gone, is no longer listed by the scan or
    /// its catalog (a font manager that deactivated a font outside the font folders), or is not
    /// visible in the platform's complete list (Font Book-disabled), so the next lookup reads the
    /// file as it is now, or finds the font missing. What was composed with the old faces must be
    /// composed again. Faces are never freed (see [`FaceRef`]): each reload of a changed file
    /// keeps the old copy. Bundled, added and document fonts are left alone. Nothing to do on
    /// wasm.
    pub fn reload_fonts(&self) -> ReloadedFonts {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _scan = self.scan_lock.lock().unwrap_or_else(PoisonError::into_inner);
            // Rescan first: a lookup after the faces are dropped finds the new files.
            let cataloged = self.load_system_fonts_locked();
            // Held across the post-scan snapshots and the stale-face prune: the scan has published
            // its catalog, and a lookup that snapshotted the old one (holding the read gate) must
            // finish inserting its faces before we drop stale faces or it could reinsert one we
            // just dropped. Not held across `load_system_fonts_locked` (the scan takes the gate
            // itself); `system_fallback`'s old-catalog snapshot remains documented there.
            let _gate = self.catalog_gate.write().unwrap_or_else(PoisonError::into_inner);
            // Read the catalog outside the `installed_files` lock: `read_catalog` may scan.
            let catalog_paths: std::collections::HashSet<std::path::PathBuf> = {
                let cat = self.read_catalog();
                cat.iter().map(|c| c.path.clone()).collect()
            };
            let visible = self.visible_paths.read().unwrap_or_else(PoisonError::into_inner).clone();
            let (changed, unlisted, hidden): (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) = {
                let mut files = self.installed_files.lock().unwrap_or_else(PoisonError::into_inner);
                let mut changed: Vec<_> = files.iter().filter(|(p, stamp)| file_stamp(p).as_ref() != Some(*stamp)).map(|(p, _)| p.clone()).collect();
                changed.sort();
                for p in &changed {
                    files.remove(p);
                }
                let mut unlisted: Vec<_> = files.keys().filter(|p| !catalog_paths.contains(*p)).cloned().collect();
                unlisted.sort();
                for p in &unlisted {
                    files.remove(p);
                }
                let mut hidden: Vec<_> = files.keys().filter(|p| visible.as_ref().is_some_and(|set| !set.contains(p.as_path()))).cloned().collect();
                hidden.sort();
                for p in &hidden {
                    files.remove(p);
                }
                (changed, unlisted, hidden)
            };
            if !changed.is_empty() || !unlisted.is_empty() || !hidden.is_empty() {
                let stale_paths: std::collections::HashSet<std::path::PathBuf> = changed.iter().chain(&unlisted).chain(&hidden).cloned().collect();
                let stale = |f: &FontFace| matches!(&f.source, FontSource::Installed(p) if stale_paths.contains(p));
                let mut dropped = std::collections::HashSet::new();
                self.faces.write().unwrap_or_else(PoisonError::into_inner).retain(|f| {
                    let keep = !stale(f);
                    if !keep {
                        dropped.insert(f.id);
                    }
                    keep
                });
                self.instances.write().unwrap_or_else(PoisonError::into_inner).retain(|(base, _), f| !dropped.contains(base) && !stale(f));
                self.outlines.lock().unwrap_or_else(PoisonError::into_inner).retain(|(face, _), _| !dropped.contains(face));
                log::debug!(
                    "reloading {} changed font files, {} no longer listed, {} not visible ({} faces)",
                    changed.len(),
                    unlisted.len(),
                    hidden.len(),
                    dropped.len()
                );
            }
            ReloadedFonts { cataloged, changed }
        }
        #[cfg(target_arch = "wasm32")]
        ReloadedFonts::default()
    }

    /// Cheap metadata check for automatic reloads: has anything the last system font scan saw
    /// changed on disk since? False before the first scan (always false on wasm). Compares the
    /// scanned folders' modification times, the cataloged files' stamps and the loaded installed
    /// files' stamps; reads metadata only.
    pub fn fonts_changed(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Copy the snapshots under the locks; read metadata outside them.
            let stamp = self.change_stamp.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let Some(stamp) = stamp else { return false };
            let installed: Vec<(std::path::PathBuf, FileStamp)> = {
                let installed = self.installed_files.lock().unwrap_or_else(PoisonError::into_inner);
                installed.iter().map(|(p, seen)| (p.clone(), *seen)).collect()
            };
            for (d, modified) in &stamp.dirs {
                let now = std::fs::metadata(d).ok().and_then(|m| m.modified().ok());
                if now != *modified {
                    return true;
                }
            }
            for (p, seen) in &stamp.files {
                if file_stamp(p) != *seen {
                    return true;
                }
            }
            installed.iter().any(|(p, seen)| file_stamp(p).as_ref() != Some(seen))
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    /// Cheap check for automatic reloads: does the platform's font list differ from the last
    /// successful scan's? False before the first scan and when the lister fails now (a failure is
    /// not a change); true when the sorted, deduplicated list differs. When the last scan's list
    /// failed (nothing recorded), any non-empty successful list is a change so the watcher
    /// recovers the platform-listed fonts; an empty list is not. Always false on wasm.
    pub fn platform_fonts_changed(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(mut current) = (self.font_files)() else { return false };
            current.sort();
            current.dedup();
            let stamp = self.change_stamp.lock().unwrap_or_else(PoisonError::into_inner).clone();
            let Some(stamp) = stamp else { return false };
            match &stamp.platform {
                Some(recorded) => current.as_slice() != recorded.as_slice(),
                None => !current.is_empty(),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    }

    /// Read an installed font file, noting its length and modification time as they were before
    /// the read (a change during it is then found by the next reload).
    #[cfg(not(target_arch = "wasm32"))]
    fn read_installed(&self, path: &std::path::Path) -> Option<Vec<u8>> {
        let stamp = file_stamp(path)?;
        let data = std::fs::read(path).ok()?;
        self.installed_files.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_path_buf(), stamp);
        Some(data)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn scan_font_dirs(&self) -> usize {
        let mut found = Vec::new();
        let mut stack = self.font_dirs.clone();
        // Each folder once, however links lead back to it.
        let mut visited = std::collections::HashSet::new();
        // The font files read, by canonical path, so the platform's list adds only the others.
        let mut scanned = std::collections::HashSet::new();
        // Every folder the walk visits (missing configured ones too), for change detection.
        let mut dirs: Vec<(std::path::PathBuf, Option<std::time::SystemTime>)> = Vec::new();
        let mut dirs_seen = std::collections::HashSet::new();
        while let Some(d) = stack.pop() {
            record_dir(&mut dirs, &mut dirs_seen, &d);
            if !visited.insert(std::fs::canonicalize(&d).unwrap_or_else(|_| d.clone())) {
                continue;
            }
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    // The font store keeps files it is still installing, or left by an
                    // interrupted install, in `.staging`: they are not installed fonts.
                    if p.file_name().is_some_and(|n| n == ".staging") && self.font_dirs.contains(&d) {
                        continue;
                    }
                    stack.push(p);
                    continue;
                }
                let ext = p.extension().and_then(std::ffi::OsStr::to_str).map(str::to_ascii_lowercase);
                if !matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc" | "otc")) {
                    continue;
                }
                scanned.insert(std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone()));
                for f in file_face_names(&p) {
                    found.push(CatalogEntry {
                        family: f.family,
                        style: f.style,
                        wws: f.wws,
                        path: p.clone(),
                        group: f.group,
                        native: f.native,
                        aliases: f.aliases,
                        postscript: f.postscript,
                        platform: false,
                        visible: true,
                    });
                }
            }
        }
        dirs.sort_by(|a, b| a.0.cmp(&b.0));
        dirs.dedup_by(|a, b| a.0 == b.0);
        // Font services name their files as they like (no extension, say): the face names read
        // decide what is a font.
        // The `.staging` folders the walk skipped are not installed fonts either, whoever lists them.
        let staging: Vec<_> = self.font_dirs.iter().filter_map(|d| std::fs::canonicalize(d.join(".staging")).ok()).collect();
        let platform_list = (self.font_files)();
        // What the visible-path publication does: `Some(Some(paths))` filters to the set,
        // `Some(None)` clears filtering, `None` (a failed list) keeps/adjusts what was there.
        let mut publish_visible: Option<Option<Arc<VisiblePaths>>> = None;
        match &platform_list {
            Some(list) => {
                let canonical = if platform_list_is_complete() && !list.is_empty() {
                    let canonical: std::collections::HashSet<std::path::PathBuf> =
                        list.iter().filter_map(|p| std::fs::canonicalize(p).ok()).collect();
                    for e in &mut found {
                        e.visible = canonical.contains(&canonical_or_raw(&e.path));
                    }
                    Some(canonical)
                } else {
                    publish_visible = Some(None);
                    None
                };
                for p in unscanned_font_files(list.clone(), &mut scanned, &staging) {
                    for f in file_face_names(&p) {
                        found.push(CatalogEntry {
                            family: f.family,
                            style: f.style,
                            wws: f.wws,
                            path: p.clone(),
                            group: f.group,
                            native: f.native,
                            aliases: f.aliases,
                            postscript: f.postscript,
                            platform: true,
                            visible: true,
                        });
                    }
                }
                if let Some(canonical) = canonical {
                    let raw = found.iter().filter(|e| e.visible).map(|e| e.path.clone()).collect();
                    let hidden = found.iter().filter(|e| !e.visible).map(|e| e.path.clone()).collect();
                    publish_visible = Some(Some(Arc::new(VisiblePaths { canonical, raw, hidden })));
                }
            }
            None => {
                // The platform list failed (a transient failure, say CoreText's): the previous
                // platform-listed entries, visibility set and platform signature are preserved
                // below, so no font is dropped or hidden by the failure.
            }
        }
        // The signature of a successful list (sorted, deduplicated); a failed list keeps the
        // previous signature.
        let platform_signature = platform_list.as_ref().map(|list| {
            let mut sorted = list.clone();
            sorted.sort();
            sorted.dedup();
            sorted
        });
        // Publish under the gate: lookups holding the read gate may be reading files from the old
        // catalog, and must finish inserting before the reload drops faces.
        let n;
        {
            let _gate = self.catalog_gate.write().unwrap_or_else(PoisonError::into_inner);
            if platform_list.is_none() {
                let (old_platform, known_paths): (Vec<CatalogEntry>, std::collections::HashSet<std::path::PathBuf>) = {
                    let old = self.catalog.read().unwrap_or_else(PoisonError::into_inner);
                    (old.iter().filter(|e| e.platform).cloned().collect(), old.iter().map(|c| c.path.clone()).collect())
                };
                // Known paths keep the previous hidden/visible state from the old set; entries for
                // paths installed during the failure stay visible.
                let old_visible = self.visible_paths.read().unwrap_or_else(PoisonError::into_inner).clone();
                if let Some(old) = old_visible.as_ref() {
                    for e in &mut found {
                        if known_paths.contains(&e.path) {
                            e.visible = old.contains(&e.path);
                        }
                    }
                }
                let mut keys: std::collections::HashSet<_> = found.iter().map(entry_key).collect();
                for e in old_platform {
                    if keys.insert(entry_key(&e)) {
                        found.push(e);
                    }
                }
                publish_visible = Some(match old_visible {
                    Some(old) => {
                        // Rebuild the raw visible and hidden sets for the catalog's entries (new
                        // ones included), keeping the previous hidden/visible state.
                        let mut raw = std::collections::HashSet::new();
                        let mut hidden = std::collections::HashSet::new();
                        let mut canonical = old.canonical.clone();
                        for e in &found {
                            if e.visible {
                                raw.insert(e.path.clone());
                                if !old.raw.contains(&e.path) {
                                    canonical.insert(canonical_or_raw(&e.path));
                                }
                            } else {
                                hidden.insert(e.path.clone());
                            }
                        }
                        Some(Arc::new(VisiblePaths { canonical, raw, hidden }))
                    }
                    None => None,
                });
            }
            let mut paths: Vec<std::path::PathBuf> = found.iter().map(|c| c.path.clone()).collect();
            paths.sort();
            paths.dedup();
            // Stamp every cataloged path as observed at this scan (missing = None), so a change is
            // reported once and quiet after a failed rescan; loaded installed files are still also
            // checked from `installed_files` by [`FontDb::fonts_changed`].
            let files: Vec<(std::path::PathBuf, Option<FileStamp>)> = paths
                .into_iter()
                .map(|p| {
                    let seen = file_stamp(&p);
                    (p, seen)
                })
                .collect();
            n = found.len();
            *self.catalog.write().unwrap_or_else(PoisonError::into_inner) = found;
            if let Some(visible) = publish_visible {
                *self.visible_paths.write().unwrap_or_else(PoisonError::into_inner) = visible;
            }
            let mut stamp = self.change_stamp.lock().unwrap_or_else(PoisonError::into_inner);
            let platform = platform_signature.or_else(|| stamp.as_ref().and_then(|s| s.platform.clone()));
            *stamp = Some(Arc::new(ChangeStamp { dirs, files, platform }));
        }
        log::debug!("cataloged {n} system font faces");
        n
    }

    /// Load the files of the installed `family`. Returns whether any face was added.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn load_cataloged(&self, family: &str) -> bool {
        // Catalog first (the initial scan publishes under the gate's write side).
        self.ensure_catalog();
        // Held from the catalog snapshot through inserting the faces, so a reload can't publish a
        // new catalog and drop a face this lookup built from the old one after the snapshot.
        let _gate = self.catalog_gate.read().unwrap_or_else(PoisonError::into_inner);
        let paths: Vec<std::path::PathBuf> = {
            let cat = self.read_catalog();
            cat.iter().filter(|c| in_catalog_family(c, family)).map(|c| c.path.clone()).collect()
        };
        let visible = self.visible_paths.read().unwrap_or_else(PoisonError::into_inner).clone();
        let paths = visible_first(paths, visible.as_deref());
        // The whole family arrives at once (see `insert_faces`).
        let mut faces = Vec::new();
        for p in paths {
            if let Some(data) = self.read_installed(&p) {
                faces.extend(self.new_faces(data, FontSource::Installed(p)));
            }
        }
        self.insert_faces(faces) > 0
    }

    /// Load the installed files that hold `style` of `family` (by its typographic or WWS names),
    /// for a family loaded before that style was installed (#2617). Each family and style is
    /// looked for once per scan of the font folders, so a style that isn't installed costs one
    /// catalog search. Returns whether any face was added.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn load_cataloged_style(&self, family: &str, style: &str) -> bool {
        // This optional exact-style upgrade must not make an already-loaded family wait for
        // startup discovery. Do not cache this early fallback: the first scan may find it.
        if !self.system_fonts_cataloged() {
            return false;
        }
        self.ensure_catalog();
        // Held from the catalog snapshot through inserting the faces, like `load_cataloged`.
        let _gate = self.catalog_gate.read().unwrap_or_else(PoisonError::into_inner);
        // `ScopedFonts` has already resolved the canonical family name. On a cached miss,
        // borrow that key and normalize style characters lazily, with shared read access.
        if self
            .styles_tried
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(family)
            .is_some_and(|styles| styles.iter().any(|tried| tried.chars().eq(norm_chars(style))))
        {
            return false;
        }
        let ns = norm(style);
        let paths: Vec<std::path::PathBuf> = {
            // Held while the catalog is read: a rescan clears it only after its catalog is in.
            let mut tried = self.styles_tried.write().unwrap_or_else(PoisonError::into_inner);
            let styles = tried.entry(family.to_string()).or_default();
            if styles.contains(&ns) {
                return false;
            }
            styles.push(ns.clone());
            let cat = self.read_catalog();
            let named = |c: &CatalogEntry| {
                (c.family.eq_ignore_ascii_case(family) && norm(&c.style) == ns)
                    || c.wws.as_ref().is_some_and(|w| w.0.eq_ignore_ascii_case(family) && norm(&w.1) == ns)
            };
            let p: Vec<_> = cat.iter().filter(|c| named(c)).map(|c| c.path.clone()).collect();
            p
        };
        let visible = self.visible_paths.read().unwrap_or_else(PoisonError::into_inner).clone();
        let paths = visible_first(paths, visible.as_deref());
        let mut faces = Vec::new();
        for p in paths {
            if let Some(data) = self.read_installed(&p) {
                faces.extend(self.new_faces(data, FontSource::Installed(p)));
            }
        }
        self.insert_faces(faces) > 0
    }

    /// Load the font files (.ttf, .otf, .ttc, .otc; not in subfolders) of a document's `Document
    /// Fonts` folder under a new scope, for that document alone: looked up through
    /// [`FontDb::scoped`], they come before the shared faces of the same family and style, until
    /// [`FontDb::close_scope`]. A file loaded before and unchanged since (same length and
    /// modification time) isn't read again: its faces are shared. The files are untrusted: past
    /// [`MAX_DOCUMENT_FONT_FILES`] (in name order), files over [`MAX_DOCUMENT_FONT_BYTES`] or past
    /// [`MAX_DOCUMENT_FONTS_TOTAL`] in all, and files that aren't fonts are skipped with a note. A
    /// missing folder loads nothing (scope 0).
    ///
    /// The folder is named by a document, so this crate does not trust it: `allow` (`Ok`, or why a
    /// path may not be read) is asked about
    /// the folder and about every font file in it before either is opened, and a path it refuses
    /// is skipped with its message (the engine passes its automation-root check; a host with no
    /// roots passes `&|_| Ok(())`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_document_fonts(&self, folder: &std::path::Path, allow: &dyn Fn(&std::path::Path) -> Result<(), String>) -> DocumentFonts {
        let mut out = DocumentFonts::default();
        if let Err(why) = allow(folder) {
            out.skipped.push(why);
            return out;
        }
        let Ok(entries) = std::fs::read_dir(folder) else { return out };
        let mut files: Vec<std::path::PathBuf> = Vec::new();
        for path in entries.flatten().map(|e| e.path()) {
            let ext = path.extension().and_then(std::ffi::OsStr::to_str).map(str::to_ascii_lowercase);
            if !matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc" | "otc")) {
                continue;
            }
            // Each file is vetted before it is touched at all, a link out of the folder included.
            match allow(&path) {
                Ok(()) if path.is_file() => files.push(path),
                Ok(()) => {}
                Err(why) => out.skipped.push(why),
            }
        }
        files.sort();
        let mut total = 0u64;
        let mut own: Vec<Arc<FontFace>> = Vec::new();
        for (n, path) in files.iter().enumerate() {
            if n == MAX_DOCUMENT_FONT_FILES {
                out.skipped.push(format!("{} more font files not loaded (at most {MAX_DOCUMENT_FONT_FILES} are)", files.len() - n));
                break;
            }
            let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            // The listed length skips oversized files unread.
            let meta = std::fs::metadata(path).ok();
            let listed = meta.as_ref().map_or(0, std::fs::Metadata::len);
            let faces = if listed > MAX_DOCUMENT_FONT_BYTES {
                Err(too_large())
            } else if total.saturating_add(listed) > MAX_DOCUMENT_FONTS_TOTAL {
                Err(over_total())
            } else {
                let modified = meta.and_then(|m| m.modified().ok());
                self.document_file(path, listed, modified, MAX_DOCUMENT_FONTS_TOTAL.saturating_sub(total))
            };
            match faces {
                Err(r) => out.skipped.push(format!("{name}: {r}")),
                Ok((faces, len)) => {
                    total = total.saturating_add(len);
                    // A family and style the folder already gave stays with its first file.
                    for f in faces {
                        if !own.iter().any(|o| o.family.eq_ignore_ascii_case(&f.family) && o.style.eq_ignore_ascii_case(&f.style)) {
                            own.push(f);
                        }
                    }
                }
            }
        }
        for s in &out.skipped {
            log::warn!("{}: {s}", folder.display());
        }
        if !own.is_empty() {
            out.scope = NEXT_SCOPE.fetch_add(1, Ordering::Relaxed);
            out.faces = own.len();
            self.scopes.write().unwrap_or_else(PoisonError::into_inner).insert(out.scope, own.into());
        }
        out
    }

    /// The faces of the document font file at `path` (`listed` bytes long, modified at
    /// `modified`): those read before if it hasn't changed since, else read now, within `room`
    /// bytes of the folder's total → (faces, bytes), or why the file is skipped.
    #[cfg(not(target_arch = "wasm32"))]
    fn document_file(
        &self,
        path: &std::path::Path,
        listed: u64,
        modified: Option<std::time::SystemTime>,
        room: u64,
    ) -> Result<(Vec<Arc<FontFace>>, u64), String> {
        use std::io::Read;
        if let Some((len, m, faces)) = self.document_files.lock().unwrap_or_else(PoisonError::into_inner).get(path)
            && (*len, *m) == (listed, modified)
        {
            return Ok((faces.clone(), listed));
        }
        // One byte past the limit catches a file that grew since it was listed.
        let mut data = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX_DOCUMENT_FONT_BYTES + 1).read_to_end(&mut data))
            .map_err(|e| format!("can't be read ({e})"))?;
        let len = data.len() as u64;
        if len > MAX_DOCUMENT_FONT_BYTES {
            return Err(too_large());
        }
        if listed.max(len) > room {
            return Err(over_total());
        }
        let data = Arc::new(data);
        let faces: Vec<Arc<FontFace>> = enumerate_faces(&data)
            .into_iter()
            .filter_map(|(i, family, style, coords)| {
                make_face(FontBytes::Owned(data.clone()), FontSource::Document(path.to_path_buf()), i, family, style, coords)
            })
            .map(Arc::new)
            .collect();
        if faces.is_empty() {
            return Err("not a font DesignCraft can read".into());
        }
        self.document_files.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_path_buf(), (listed, modified, faces.clone()));
        Ok((faces, len))
    }

    /// Load a system font covering `c` (preferred fallback families first, then any cataloged
    /// file under 40 MB). Returns true if one was loaded. Misses are remembered.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn system_fallback(&self, c: char) -> bool {
        if c.is_control() || c.is_whitespace() {
            return false;
        }
        let generation = {
            let sys = self.sys.lock().unwrap_or_else(PoisonError::into_inner);
            if !sys.enabled || sys.misses.contains(&c) {
                return false;
            }
            sys.generation
        };
        let covered = |db: &FontDb| db.read_faces().iter().any(|f| f.covers(c));
        let cataloged: Vec<String> = self.read_catalog().iter().map(|e| e.family.clone()).collect();
        for fam in SYSTEM_FALLBACKS {
            if !self.is_loaded(fam) && cataloged.iter().any(|f| f.eq_ignore_ascii_case(fam)) {
                self.load_cataloged(fam);
                if covered(self) {
                    return true;
                }
            }
        }
        // Residual: this path snapshot is read without the catalog gate, so a reload publishing a
        // new catalog between the snapshot and `add_faces` can leave a face for a removed path
        // loaded (faces are never freed by this path). `load_cataloged` below takes the gate
        // itself, so this path is not wrapped in the gate (it can run under `sys`).
        let mut paths: Vec<std::path::PathBuf> = self.catalog.read().unwrap_or_else(PoisonError::into_inner).iter().map(|e| e.path.clone()).collect();
        paths.sort_by(|a, b| by_precedence(a, b));
        paths.dedup();
        #[cfg(all(test, target_os = "linux"))]
        {
            let hook = self.fallback_snapshot_hook.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(hook) = hook {
                let _ = hook.reached.send(());
                hook.resume.wait();
            }
        }
        for p in paths {
            let Some(stamp) = file_stamp(&p).filter(|s| s.0 <= 40 << 20) else { continue };
            let cached =
                self.sys.lock().unwrap_or_else(PoisonError::into_inner).coverage.get(&p).filter(|(s, _)| *s == stamp).map(|(_, r)| r.clone());
            let mut data = None;
            let ranges = match cached {
                Some(r) => r,
                None => {
                    let Some(d) = self.read_installed(&p) else { continue };
                    let r = Arc::new(coverage_ranges(&d));
                    let mut sys = self.sys.lock().unwrap_or_else(PoisonError::into_inner);
                    if sys.coverage_ranges + r.len() <= super::fallback::MAX_COVERAGE_RANGES {
                        sys.coverage_ranges += r.len();
                        if let Some((_, old)) = sys.coverage.insert(p.clone(), (stamp, r.clone())) {
                            sys.coverage_ranges -= old.len();
                        }
                    }
                    data = Some(d);
                    r
                }
            };
            let cp = u32::from(c);
            if !ranges.iter().any(|&(lo, hi)| (lo..=hi).contains(&cp)) {
                continue;
            }
            let Some(data) = data.or_else(|| self.read_installed(&p)) else { continue };
            if self.add_faces(data, FontSource::Installed(p)) > 0 && covered(self) {
                return true;
            }
        }
        let mut sys = self.sys.lock().unwrap_or_else(PoisonError::into_inner);
        if sys.generation == generation {
            sys.misses.insert(c);
        }
        false
    }
}

impl ScopedFonts<'_> {
    /// `family`'s kind (format, class, PANOSE) and when its file was added, read from its Regular
    /// face (else its first), for the font menus' filters, which look at every family. A face
    /// already loaded is asked; an installed family that isn't loaded is read from its file, which
    /// is then let go rather than kept loaded. None for an unknown family or an unreadable file.
    pub fn family_kind(&self, family: &str) -> Option<(crate::kind::FaceKind, Option<std::time::SystemTime>)> {
        let styles = self.styles(family);
        let style = styles.iter().find(|s| *s == "Regular").or(styles.first())?.clone();
        if self.own().iter().chain(self.db.read_faces().iter()).any(|f| f.family.eq_ignore_ascii_case(family)) {
            let f = self.find(family, &style)?;
            return Some((f.kind(), f.added()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = {
                let cat = self.db.read_catalog();
                let of_family = |c: &&CatalogEntry| c.family.eq_ignore_ascii_case(family);
                let entry = cat.iter().filter(of_family).find(|c| norm(&c.style) == norm(&style)).or_else(|| cat.iter().find(of_family));
                entry.map(|c| c.path.clone())?
            };
            if std::fs::metadata(&path).ok()?.len() > MAX_DOCUMENT_FONT_BYTES {
                return None;
            }
            let data = Arc::new(std::fs::read(&path).ok()?);
            let found = enumerate_faces(&data);
            let pick = found
                .iter()
                .find(|(_, f, st, _)| f.eq_ignore_ascii_case(family) && norm(st) == norm(&style))
                .or_else(|| found.iter().find(|(_, f, _, _)| f.eq_ignore_ascii_case(family)))?
                .clone();
            let (index, fam, st, coords) = pick;
            let face = make_face(FontBytes::Owned(data.clone()), FontSource::Installed(path), index, fam, st, coords)?;
            Some((face.kind(), face.added()))
        }
        #[cfg(target_arch = "wasm32")]
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn too_large() -> String {
    format!("larger than {} MB", MAX_DOCUMENT_FONT_BYTES >> 20)
}

#[cfg(not(target_arch = "wasm32"))]
fn over_total() -> String {
    format!("over the {} MB the folder's fonts may take in all", MAX_DOCUMENT_FONTS_TOTAL >> 20)
}
