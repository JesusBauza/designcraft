//! Installed system fonts: found by family name by every lookup, whatever ran before it (#22).

use std::path::{Path, PathBuf};

use crate::fontdb::*;

const FAMILY: &str = "Sysfont Sans3";

/// A bundled Source Sans 3 file renamed [`FAMILY`] (as long as the original name).
fn renamed(file: &str) -> Vec<u8> {
    let mut data = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts").join(file)).unwrap();
    let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    for (from, to) in [(utf16("Source Sans 3"), utf16(FAMILY)), (b"Source Sans 3".to_vec(), FAMILY.as_bytes().to_vec())] {
        let mut i = 0;
        while let Some(at) = data[i..].windows(from.len()).position(|w| w == from) {
            data[i + at..i + at + to.len()].copy_from_slice(&to);
            i += at + to.len();
        }
    }
    data
}

/// The fonts in `faces` as one collection (TTC) file.
fn collection(faces: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"ttcf".to_vec();
    out.extend_from_slice(&0x0001_0000_u32.to_be_bytes());
    out.extend_from_slice(&(faces.len() as u32).to_be_bytes());
    let mut base = 12 + 4 * faces.len();
    for f in faces {
        out.extend_from_slice(&(base as u32).to_be_bytes());
        base += f.len();
    }
    for f in faces {
        // Table offsets count from the start of the collection.
        let start = out.len() as u32;
        let mut f = f.clone();
        let tables = u16::from_be_bytes([f[4], f[5]]) as usize;
        for r in 0..tables {
            let at = 12 + r * 16 + 8;
            let off = u32::from_be_bytes(f[at..at + 4].try_into().unwrap()) + start;
            f[at..at + 4].copy_from_slice(&off.to_be_bytes());
        }
        out.extend_from_slice(&f);
    }
    out
}

/// A font folder (with a subfolder, a damaged font and a file that isn't a font) holding
/// [`FAMILY`] Regular and Bold.
fn font_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dc-sysfonts-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Sub")).unwrap();
    std::fs::write(dir.join("Sysfont-Regular.ttf"), renamed("SourceSans3-Regular.ttf")).unwrap();
    std::fs::write(dir.join("Sub/Sysfont-Bold.TTF"), renamed("SourceSans3-Bold.ttf")).unwrap();
    std::fs::write(dir.join("damaged.ttf"), b"ttcf\0\x01\0\0\xff\xff\xff\xff").unwrap();
    std::fs::write(dir.join("readme.txt"), FAMILY).unwrap();
    dir
}

fn has(list: &[String], family: &str) -> bool {
    list.iter().any(|f| f == family)
}

#[test]
fn every_lookup_by_name_finds_installed_fonts_in_a_fresh_database() {
    let dir = font_dir("fresh");
    // Each lookup is the first thing a new database is asked. A folder listed twice is read once.
    let db = || FontDb::with_font_dirs(vec![dir.clone(), dir.join("Sub/..")]);
    let f = db().face("sysfont sans3", "Bold");
    assert_eq!((f.family.as_str(), f.style.as_str()), (FAMILY, "Bold"));
    assert!(db().has_family(FAMILY));
    assert!(has(&db().families(), FAMILY));
    assert_eq!(db().styles(FAMILY), ["Regular", "Bold"]);
    assert_eq!(db().load_system_fonts(), 2);
    // Missing fonts stay missing.
    let db = db();
    assert!(!db.has_family("No Such Font"));
    assert_eq!(db.face("No Such Font", "Regular").family, FALLBACK_FAMILY);
}

/// A family that is both installed and bundled in an application (Microsoft Word's own Times New
/// Roman next to the system's, which is a different version with other ligatures) loads from the
/// installed file, whatever the paths sort like: the font InDesign sets the text in.
#[test]
fn an_installed_font_comes_before_one_bundled_in_an_application() {
    let base = std::env::temp_dir().join(format!("dc-sysfonts-{}-bundled", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    // The bundle's folder sorts before the installed one.
    let bundled = base.join("a/Office.app/Contents/Resources/DFonts");
    let installed = base.join("z/Fonts");
    for d in [&bundled, &installed] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::write(d.join("Sysfont-Regular.ttf"), renamed("SourceSans3-Regular.ttf")).unwrap();
    }
    let db = FontDb::with_font_dirs(vec![bundled.clone(), installed.clone()]);
    let face = db.face(FAMILY, "Regular");
    let path = face.source.path().expect("an installed file").to_path_buf();
    assert!(path.starts_with(&installed), "loaded from {path:?}");
    // With only the bundle, its font is still there.
    let only = FontDb::with_font_dirs(vec![bundled.clone()]).face(FAMILY, "Regular");
    assert!(only.source.path().is_some_and(|p| p.starts_with(&bundled)));
}

#[test]
fn the_scan_reads_collections_and_loads_fonts_only_when_used() {
    let dir = font_dir("collection");
    std::fs::remove_file(dir.join("Sysfont-Regular.ttf")).unwrap();
    std::fs::remove_file(dir.join("Sub/Sysfont-Bold.TTF")).unwrap();
    std::fs::write(dir.join("Sysfont.ttc"), collection(&[renamed("SourceSans3-Regular.ttf"), renamed("SourceSans3-Bold.ttf")])).unwrap();
    let db = FontDb::with_font_dirs(vec![dir.clone()]);
    assert_eq!(db.styles(FAMILY), ["Regular", "Bold"]);
    // Cataloged, not loaded.
    assert!(!db.is_loaded(FAMILY));
    let bold = db.face(FAMILY, "Bold");
    assert_eq!((bold.style.as_str(), bold.index()), ("Bold", 1));
    assert_eq!(db.face(FAMILY, "Regular").index(), 0, "the collection's faces load together");
}

#[test]
fn rescanning_finds_fonts_installed_since() {
    let dir = font_dir("rescan");
    let later = dir.join("Later");
    let db = FontDb::with_font_dirs(vec![later.clone()]);
    assert!(!db.has_family(FAMILY));
    std::fs::create_dir_all(&later).unwrap();
    std::fs::copy(dir.join("Sysfont-Regular.ttf"), later.join("Sysfont-Regular.ttf")).unwrap();
    assert!(!db.has_family(FAMILY), "the folders are scanned once, not on every miss");
    assert_eq!(db.load_system_fonts(), 1);
    assert!(db.has_family(FAMILY) && has(&db.families(), FAMILY));
}

#[test]
fn reloading_finds_a_style_installed_since_its_family_was_loaded() {
    // #2617: the family's Regular is in use; its Bold is installed while the app runs.
    let dir = font_dir("new-style");
    let later = dir.join("Later");
    std::fs::create_dir_all(&later).unwrap();
    std::fs::copy(dir.join("Sysfont-Regular.ttf"), later.join("Sysfont-Regular.ttf")).unwrap();
    let db = FontDb::with_font_dirs(vec![later.clone()]);
    assert_eq!(db.face(FAMILY, "Regular").style, "Regular");
    assert!(db.is_loaded(FAMILY));
    assert!(!db.scoped(0).has_style(FAMILY, "Bold"));
    std::fs::copy(dir.join("Sub/Sysfont-Bold.TTF"), later.join("Sysfont-Bold.ttf")).unwrap();
    assert_eq!(db.reload_fonts().cataloged, 2);
    assert_eq!(db.face(FAMILY, "Bold").style, "Bold");
    assert!(db.scoped(0).has_style(FAMILY, "Bold"));
    assert_eq!(db.face(FAMILY, "Regular").style, "Regular");
    // A style still missing is the closest one, as before.
    assert_eq!(db.face(FAMILY, "Light").style, "Regular");
    assert!(!db.scoped(0).has_style(FAMILY, "Light"));
}

#[test]
fn a_background_scan_serves_the_first_lookup() {
    let dir = font_dir("background");
    let db: &'static FontDb = Box::leak(Box::new(FontDb::with_font_dirs(vec![dir])));
    db.scan_in_background();
    // Waits for the scan when it is still running.
    assert!(has(&db.families(), FAMILY));
    assert_eq!(db.load_system_fonts(), 2, "a rescan catalogs the two faces again");
}

#[cfg(unix)]
#[test]
fn a_link_back_to_a_parent_folder_ends_the_scan() {
    let dir = font_dir("loop");
    std::os::unix::fs::symlink(&dir, dir.join("Sub/loop")).unwrap();
    let db = FontDb::with_font_dirs(vec![dir]);
    assert_eq!(db.load_system_fonts(), 2);
}

/// The folder a font service keeps its fonts in, outside the font folders, and the font folder
/// of [`fonts_the_platform_lists_outside_the_font_folders_are_cataloged_once`].
fn service_dirs() -> (PathBuf, PathBuf) {
    let tmp = std::env::temp_dir();
    let id = std::process::id();
    (tmp.join(format!("dc-sysfonts-{id}-service")), tmp.join(format!("dc-sysfonts-{id}-platform")))
}

/// The platform's list: a font service's file without an extension (twice, as for each face of a
/// collection), a font folder's file by another path, a file gone since and a folder.
fn service_files() -> Option<Vec<PathBuf>> {
    let (service, folder) = service_dirs();
    Some(vec![
        service.join(".r/.12345"),
        folder.join("Sub/../Sysfont-Regular.ttf"),
        service.join(".r/.12345"),
        service.join("gone.otf"),
        service.clone(),
    ])
}

#[test]
fn fonts_the_platform_lists_outside_the_font_folders_are_cataloged_once() {
    let (service, folder) = service_dirs();
    let dir = font_dir("platform");
    assert_eq!(dir, folder);
    let _ = std::fs::remove_dir_all(&service);
    std::fs::create_dir_all(service.join(".r")).unwrap();
    std::fs::write(service.join(".r/.12345"), renamed("SourceSans3-It.ttf")).unwrap();
    let db = FontDb { font_files: service_files, ..FontDb::with_font_dirs(vec![dir]) };
    // On macOS the non-empty complete list filters the menus: Bold isn't listed, so only the
    // visible styles show (Bold is still cataloged and resolves).
    #[cfg(target_os = "macos")]
    let expected_styles = ["Regular", "Italic"];
    #[cfg(not(target_os = "macos"))]
    let expected_styles = ["Regular", "Bold", "Italic"];
    assert_eq!(db.styles(FAMILY), expected_styles);
    assert_eq!(db.load_system_fonts(), 3, "the font folder's Regular listed again isn't cataloged twice");
    assert_eq!(db.face(FAMILY, "Bold").style, "Bold");
    let italic = db.face(FAMILY, "Italic");
    assert_eq!(italic.style, "Italic");
    assert_eq!(italic.source.path(), Some(service.join(".r/.12345").as_path()));
    let _ = std::fs::remove_dir_all(&service);
}

#[test]
fn a_familys_kind_is_read_without_keeping_it_loaded() {
    let dir = font_dir("kind");
    let db = FontDb::with_font_dirs(vec![dir]);
    db.load_system_fonts();
    let fonts = db.scoped(0);
    let (kind, added) = fonts.family_kind(FAMILY).expect("an installed family");
    assert_eq!(kind.class, crate::kind::FontClass::SansSerif);
    assert!(added.is_some(), "the file's date");
    assert!(!db.is_loaded(FAMILY), "the file was read and let go");
    // A loaded family is asked directly, with the same answer.
    let _ = fonts.face(FAMILY, "Regular");
    assert!(db.is_loaded(FAMILY));
    assert_eq!(fonts.family_kind(FAMILY).map(|(k, _)| k.class), Some(crate::kind::FontClass::SansSerif));
    assert!(fonts.family_kind("No Such Family").is_none());
}

#[test]
fn the_scan_reads_names_without_loading_the_font() {
    let dir = font_dir("names");
    let names: Vec<(String, String)> = file_face_names(&dir.join("Sysfont-Regular.ttf")).into_iter().map(|f| (f.family, f.style)).collect();
    assert_eq!(names, [(FAMILY.to_string(), "Regular".to_string())]);
    assert!(file_face_names(&dir.join("damaged.ttf")).is_empty());
    assert!(file_face_names(&dir.join("readme.txt")).is_empty());
    assert!(file_face_names(&dir.join("missing.ttf")).is_empty());
}

#[test]
fn faces_without_outlines_are_not_cataloged() {
    // A face whose glyphs live in a table nothing draws from (`hvgl`, say) lists no face; in a
    // collection, its drawable sibling is still listed.
    let regular = renamed("SourceSans3-Regular.ttf");
    let mut hvgl = renamed("SourceSans3-It.ttf");
    let tables = u16::from_be_bytes([hvgl[4], hvgl[5]]) as usize;
    let glyf = (0..tables).map(|r| 12 + r * 16).find(|&at| &hvgl[at..at + 4] == b"glyf").unwrap();
    hvgl[glyf..glyf + 4].copy_from_slice(b"hvgl");
    let dir = std::env::temp_dir().join(format!("dc-sysfonts-outlines-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("hvgl.ttf"), &hvgl).unwrap();
    std::fs::write(dir.join("mixed.ttc"), collection(&[hvgl, regular])).unwrap();
    assert!(file_face_names(&dir.join("hvgl.ttf")).is_empty());
    let names: Vec<String> = file_face_names(&dir.join("mixed.ttc")).into_iter().map(|f| f.style).collect();
    assert_eq!(names, ["Regular"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn font_menus_group_installed_and_loaded_fonts_without_loading_them() {
    use crate::testing::{font_with, with_code_pages, with_names};
    use crate::{FamilyInfo, FontGroup};
    let dir = std::env::temp_dir().join(format!("dc-sysfonts-groups-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let names = |family: &str, lang: u16, native: &str| {
        let font = font_with(family, &['a']).unwrap();
        with_names(&font, &[(3, 1, 0x409, 1, family), (3, 1, 0x409, 2, "Regular"), (3, 1, lang, 1, native)]).unwrap()
    };
    std::fs::write(dir.join("jp.ttf"), names("Groups Mincho", 0x0411, "グループ明朝")).unwrap();
    // Declares nothing (no code pages): its kana make it Japanese, read from the cmap.
    std::fs::write(dir.join("kana.otf"), with_code_pages(font_with("Groups Kana", &['a', 'あ']).unwrap(), 0, 0).unwrap()).unwrap();
    let db = FontDb::with_font_dirs(vec![dir.clone()]);
    db.set_system_fallback(false);
    db.add_font(with_code_pages(font_with("Groups Ming", &['a']).unwrap(), 1 << 20, 0).unwrap());
    let infos = db.scoped(0).family_infos();
    let find = |f: &str| infos.iter().find(|i| i.family == f).cloned().unwrap_or_else(|| panic!("{f} in {infos:?}"));
    assert_eq!(find("Groups Mincho"), FamilyInfo { family: "Groups Mincho".into(), group: FontGroup::Japanese, native: Some("グループ明朝".into()) });
    assert_eq!(find("Groups Kana").group, FontGroup::Japanese);
    assert_eq!(find("Groups Ming").group, FontGroup::ChineseTraditional);
    assert_eq!(find(crate::DEFAULT_FAMILY).group, FontGroup::Western);
    assert!(!db.is_loaded("Groups Mincho"), "the scan read its tables, not the font");
    // Families are listed once.
    assert_eq!(infos.iter().filter(|i| i.family == "Groups Mincho").count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rescanning_retries_missing_glyphs_and_absent_fallback_families() {
    use crate::testing::font_with;
    let dir = font_dir("rescan-fallback-ttf");
    // Only synthetic TTF files in this folder are scanned. Keep the loaded Latin fallback
    // alone so optional craft-fonts cannot provide the characters used by this fixture.
    let db = FontDb::with_font_dirs(vec![dir.clone()]);
    db.faces.write().unwrap().retain(|f| f.family == FALLBACK_FAMILY);
    let c = '\u{1e900}';
    assert!(db.fallback_for(c, 0, None).is_none());
    // A loaded non-chain face supplies Hangul while all installed Korean chain faces are absent.
    db.add_font(font_with("Earlier Korean Fallback", &['가']).unwrap());
    let chain_family = "Noto Serif CJK KR";
    assert!(!db.has_family(chain_family));
    assert_eq!(db.fallback_for('가', 0, Some("ko")).unwrap().family, "Earlier Korean Fallback");
    let family = "Installed After Glyph Miss";
    std::fs::write(dir.join("Later.ttf"), font_with(family, &[c]).unwrap()).unwrap();
    std::fs::write(dir.join("LaterKorean.ttf"), font_with(chain_family, &['가']).unwrap()).unwrap();
    // Before an explicit rescan, both fallbacks still use the previous catalog.
    assert!(db.fallback_for(c, 0, None).is_none());
    assert_eq!(db.fallback_for('가', 0, Some("ko")).unwrap().family, "Earlier Korean Fallback");
    assert_eq!(db.load_system_fonts(), 4);
    assert!(db.has_family(family) && db.has_family(chain_family));
    assert_eq!(db.fallback_for(c, 0, None).unwrap().family, family);
    assert_eq!(db.fallback_for('가', 0, Some("ko")).unwrap().family, chain_family);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn a_rescan_does_not_cache_an_older_in_flight_glyph_miss() {
    use crate::testing::font_with;
    use std::sync::{Barrier, mpsc};
    use std::time::Duration;

    let dir = font_dir("rescan-in-flight-ttf");
    let db = Arc::new(FontDb::with_font_dirs(vec![dir.clone()]));
    // Optional craft-fonts must not supply the test glyph from an already loaded face.
    db.faces.write().unwrap().retain(|f| f.family == FALLBACK_FAMILY);
    let c = '\u{1e900}';
    let family = "Installed During Glyph Lookup";
    let font = font_with(family, &[c]).unwrap();
    assert!(db.read_faces().iter().all(|f| !f.covers(c)));
    assert_eq!(db.load_system_fonts(), 2);

    let deadline = Duration::from_secs(10);
    let (reached_tx, reached_rx) = mpsc::sync_channel(1);
    let resume = Arc::new(Barrier::new(2));
    *db.fallback_snapshot_hook.lock().unwrap() = Some(FallbackSnapshotHook { reached: reached_tx, resume: resume.clone() });
    let (lookup_tx, lookup_rx) = mpsc::sync_channel(1);
    let lookup_db = db.clone();
    let lookup = std::thread::spawn(move || {
        let face = lookup_db.fallback_for(c, 0, None).map(|f| f.family.clone());
        let _ = lookup_tx.send(face);
    });
    reached_rx.recv_timeout(deadline).expect("the lookup must reach its old catalog snapshot");

    // Finish the rescan while the old lookup is paused. A timeout also detects accidentally
    // holding sys/catalog locks at the hook; release the lookup before reporting that failure.
    let (scan_tx, scan_rx) = mpsc::sync_channel(1);
    let scan_db = db.clone();
    let scan = std::thread::spawn(move || {
        let result = std::fs::write(dir.join("Later.ttf"), font).map(|()| scan_db.load_system_fonts());
        let _ = scan_tx.send(result);
    });
    let scanned = scan_rx.recv_timeout(deadline);
    resume.wait();
    let old_face = lookup_rx.recv_timeout(deadline).expect("the old lookup must finish after release");
    lookup.join().unwrap();
    assert_eq!(scanned.expect("the rescan must finish before releasing the old lookup").unwrap(), 3);
    scan.join().unwrap();
    assert!(old_face.is_none(), "the paused lookup only searched the old paths");
    assert!(db.has_family(family));
    assert!(!db.is_loaded(family), "a rescan catalogs the font without loading it");
    // The old miss must not hide the new catalog entry; no second rescan is performed.
    assert_eq!(db.fallback_for(c, 0, None).unwrap().family, family);
    std::fs::remove_dir_all(db.font_dirs.first().unwrap()).unwrap();
}

#[test]
fn installed_and_loaded_fonts_are_found_by_postscript_name() {
    let dir = std::env::temp_dir().join(format!("dc-sysfonts-postscript-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ps.ttf"), crate::testing::font_with("DC Test PS Installed", &['a']).unwrap()).unwrap();
    let db = FontDb::with_font_dirs(vec![dir]);
    let found = Some(("DC Test PS Installed".to_string(), "Regular".to_string()));
    // From the catalog, without loading the font; case doesn't matter.
    assert_eq!(db.postscript_face("dctestpsinstalled-regular"), found);
    assert!(!db.is_loaded("DC Test PS Installed"));
    // Bundled and added (loaded) faces.
    assert_eq!(db.postscript_face("SourceSerif4-Semibold"), Some(("Source Serif 4".to_string(), "Semibold".to_string())));
    db.add_font(crate::testing::font_with("DC Test PS Added", &['a']).unwrap());
    assert_eq!(db.postscript_face("DCTestPSAdded-Regular"), Some(("DC Test PS Added".to_string(), "Regular".to_string())));
    // A family name isn't a PostScript name.
    assert_eq!(db.postscript_face("Source Serif 4"), None);
    assert_eq!(db.postscript_face("NoSuchFont-Regular"), None);
}

/// Write `font` to `path` with a modification time `secs` from now, so a rewrite of the same
/// length still reads as changed however coarse the file system's clock.
fn write_font(path: &Path, font: &[u8], secs: u64) {
    std::fs::write(path, font).unwrap();
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(secs)).unwrap();
}

#[test]
fn reloading_reads_changed_font_files_again_and_keeps_the_others() {
    use crate::testing::font_with_glyph;
    let dir = font_dir("reload");
    let family = "DC Test Reloaded";
    let path = dir.join("Reloaded.ttf");
    write_font(&path, &font_with_glyph(family, &['a'], 'W').unwrap(), 10);
    let db = FontDb::with_font_dirs(vec![dir.clone()]);
    let before = db.face(family, "Regular");
    let wide = before.advance(before.glyph_for('a'));
    let kept = db.face(FAMILY, "Regular");
    // The font is edited and installed again under the same name (#328).
    write_font(&path, &font_with_glyph(family, &['a'], 'i').unwrap(), 20);
    assert_eq!(db.face(family, "Regular").id(), before.id(), "a lookup alone doesn't read the file again");
    let reloaded = db.reload_fonts();
    assert_eq!(reloaded.changed, std::slice::from_ref(&path));
    assert_eq!(reloaded.cataloged, 3);
    let after = db.face(family, "Regular");
    assert_ne!(after.id(), before.id());
    let narrow = after.advance(after.glyph_for('a'));
    assert!(narrow < wide, "the edited font sets 'a' as its i: {narrow} vs {wide}");
    assert_eq!(db.face(FAMILY, "Regular").id(), kept.id(), "unchanged files aren't read again");
    assert_eq!(db.reload_fonts().changed, Vec::<PathBuf>::new(), "nothing changed since");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reloading_lets_go_of_removed_fonts_and_finds_new_ones() {
    let dir = font_dir("reload-removed");
    let removed = dir.join("Removed.ttf");
    write_font(&removed, &crate::testing::font_with("DC Test Removed", &['a']).unwrap(), 10);
    let db = FontDb::with_font_dirs(vec![dir.clone()]);
    assert_eq!(db.face("DC Test Removed", "Regular").family, "DC Test Removed");
    std::fs::remove_file(&removed).unwrap();
    write_font(&dir.join("Added.ttf"), &crate::testing::font_with("DC Test Added Later", &['a']).unwrap(), 10);
    assert_eq!(db.reload_fonts().changed, [removed]);
    assert!(!db.has_family("DC Test Removed"));
    assert_eq!(db.face("DC Test Removed", "Regular").family, FALLBACK_FAMILY);
    assert!(db.has_family("DC Test Added Later"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A loaded family's closest style must remain usable while the initial catalog is busy.
/// The catalog here is produced by the real scanner from our existing synthetic-font helper.
#[test]
fn a_missing_style_does_not_wait_for_the_initial_scan_and_retries_afterward() {
    use std::sync::mpsc;
    use std::time::Duration;
    let dir = font_dir("initial-style-wait");
    let installed = dir.join("Later");
    std::fs::create_dir_all(&installed).unwrap();
    let bytes =
        crate::testing::font_with_names(&[(1, FALLBACK_FAMILY), (2, "Catalog Only"), (16, FALLBACK_FAMILY), (17, "Catalog Only")], &['X']).unwrap();
    std::fs::write(installed.join("Catalog Only.ttf"), &bytes).unwrap();
    let scanned = FontDb::with_font_dirs(vec![installed]);
    assert_eq!(scanned.load_system_fonts(), 1);
    let catalog = scanned.catalog.read().unwrap().clone();
    let db = Arc::new(FontDb::with_font_dirs(Vec::new()));
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let scan_db = db.clone();
    let scan = std::thread::spawn(move || {
        scan_db.cataloged.get_or_init(|| {
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            *scan_db.catalog.write().unwrap() = catalog;
        });
    });
    started_rx.recv().unwrap();
    let (done_tx, done_rx) = mpsc::channel();
    let lookup_db = db.clone();
    let lookup = std::thread::spawn(move || done_tx.send(lookup_db.face(FALLBACK_FAMILY, "Catalog Only")).unwrap());
    // A timeout detects the forbidden dependency on scan completion, rather than benchmarking.
    let before_scan = done_rx.recv_timeout(Duration::from_secs(5));
    release_tx.send(()).unwrap();
    scan.join().unwrap();
    lookup.join().unwrap();
    let closest = before_scan.expect("an already-loaded family must not wait for the initial system scan");
    assert_eq!(closest.family, FALLBACK_FAMILY);
    assert_ne!(closest.style, "Catalog Only");
    let exact = db.face(FALLBACK_FAMILY, "Catalog Only");
    assert_eq!(exact.style, "Catalog Only", "the early fallback must not become a stale negative cache entry");
    assert_eq!(exact.data(), bytes);
    assert!(matches!(exact.source, FontSource::Installed(_)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn repeated_missing_styles_do_not_queue_behind_another_cache_reader() {
    use std::sync::mpsc;
    use std::time::Duration;
    let db = FontDb::with_font_dirs(Vec::new());
    db.load_system_fonts();
    let closest = db.face(FALLBACK_FAMILY, "Light");
    let held = db.styles_tried.read().unwrap();
    let (done_tx, done_rx) = mpsc::channel();
    let finished = std::thread::scope(|scope| {
        let lookup = scope.spawn(|| {
            for style in ["Light", "LIGHT", "L i-ghT"] {
                assert_eq!(db.face("SOURCE SANS 3", style).id(), closest.id());
            }
            done_tx.send(()).unwrap();
        });
        let finished = done_rx.recv_timeout(Duration::from_secs(5));
        drop(held);
        lookup.join().unwrap();
        finished
    });
    assert!(finished.is_ok(), "cached misses must share read access instead of serializing lookup threads");
}

/// Fonts a Flatpak sandbox shows from the host (#2576) and fonts in the suite's font store
/// (#3253) are found like any installed font.
#[test]
fn flatpak_host_fonts_and_the_font_store_are_installed_fonts() {
    let root = std::env::temp_dir().join(format!("dc-sysfonts-env-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let data = root.join("home/.var/app/designcraft/data");
    let env = craft_font_catalog::FontEnv {
        os: craft_font_catalog::Os::Unix,
        root: root.clone(),
        home: Some(root.join("home")),
        xdg_data_home: Some(data.clone()),
        flatpak: true,
        ..Default::default()
    };
    let host = root.join("run/host/user-fonts");
    let store = craft_font_catalog::font_store_dir(&env).unwrap();
    for (dir, file, from) in [(&host, "Sysfont-Regular.ttf", "SourceSans3-Regular.ttf"), (&store, "sysfont/Sysfont-Bold.ttf", "SourceSans3-Bold.ttf")]
    {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), renamed(from)).unwrap();
    }
    let db = FontDb::with_font_dirs(font_dirs_in(&env, None));
    assert_eq!(db.styles(FAMILY), ["Regular", "Bold"]);
    let _ = std::fs::remove_dir_all(&root);
}

/// A Flatpak's `XDG_DATA_HOME` is private to the app: the shared font store is read from the
/// host's data folder, whether the host moved it or not.
#[test]
fn a_flatpak_reads_the_hosts_font_store() {
    let root = std::env::temp_dir().join(format!("dc-sysfonts-host-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (case, moved) in [("default", false), ("moved", true)] {
        let home = root.join(case).join("home");
        let data = if moved { root.join(case).join("data") } else { home.join(".local/share") };
        let env = craft_font_catalog::FontEnv {
            os: craft_font_catalog::Os::Unix,
            root: root.join(case),
            home: Some(home.clone()),
            xdg_data_home: Some(home.join(".var/app/designcraft/data")),
            flatpak: true,
            ..Default::default()
        };
        let family = data.join("craft-fonts/sysfont");
        std::fs::create_dir_all(&family).unwrap();
        std::fs::write(family.join("Sysfont-Regular.ttf"), renamed("SourceSans3-Regular.ttf")).unwrap();
        let db = FontDb::with_font_dirs(font_dirs_in(&env, moved.then_some(data)));
        assert_eq!(db.styles(FAMILY), ["Regular"], "{case}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// The platform's font list, for [`reloading_lets_go_of_fonts_the_platform_no_longer_lists`] only:
/// tests run in parallel, so another test using it would race.
static LISTED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn listed() -> Option<Vec<PathBuf>> {
    Some(LISTED.lock().unwrap().clone())
}

/// A font service lists a font outside the font folders at first; when it deactivates the font
/// the file stays on disk unchanged, but the rescan no longer lists it. Reloading must let go of
/// the loaded face (without reporting the unchanged file as changed), and reactivating reads the
/// file fresh.
#[test]
fn reloading_lets_go_of_fonts_the_platform_no_longer_lists() {
    let root = std::env::temp_dir().join(format!("dc-sysfonts-unlisted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let service = root.join("service/.r");
    let fonts = root.join("fonts");
    std::fs::create_dir_all(&service).unwrap();
    std::fs::create_dir_all(&fonts).unwrap();
    let path = service.join(".12345");
    std::fs::write(&path, renamed("SourceSans3-It.ttf")).unwrap();
    *LISTED.lock().unwrap() = vec![path.clone()];
    let db = FontDb { font_files: listed, ..FontDb::with_font_dirs(vec![fonts]) };
    let face = db.face(FAMILY, "Italic");
    assert_eq!(face.family, FAMILY);
    assert_eq!(face.source.path(), Some(path.as_path()));
    assert!(db.has_family(FAMILY) && has(&db.families(), FAMILY));
    let before = face.id();
    // The font manager deactivates it: the file is untouched, the platform stops listing it.
    LISTED.lock().unwrap().clear();
    let reloaded = db.reload_fonts();
    assert_eq!(reloaded.changed, Vec::<PathBuf>::new(), "an unchanged file isn't reported changed");
    assert!(!db.has_family(FAMILY));
    assert!(!has(&db.families(), FAMILY));
    assert_eq!(db.face(FAMILY, "Italic").family, FALLBACK_FAMILY);
    // Reactivated: found again, read fresh from the same unchanged file.
    *LISTED.lock().unwrap() = vec![path.clone()];
    assert_eq!(db.reload_fonts().changed, Vec::<PathBuf>::new());
    assert!(db.has_family(FAMILY));
    let face = db.face(FAMILY, "Italic");
    assert_eq!(face.family, FAMILY);
    assert_eq!(face.source.path(), Some(path.as_path()));
    assert_ne!(face.id(), before, "reactivated font is read fresh");
    LISTED.lock().unwrap().clear();
    let _ = std::fs::remove_dir_all(&root);
}

/// The user's macOS font folder (`~/Library/Fonts`) is scanned with its subfolders and uppercase
/// extensions, and the #328 reload flows (edit in place, remove, install again under a new name)
/// work on it.
#[test]
fn macos_user_font_folder_fonts_are_found_and_reload_reads_changes() {
    use crate::testing::font_with_glyph;
    let root = std::env::temp_dir().join(format!("dc-sysfonts-macos-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let env =
        craft_font_catalog::FontEnv { os: craft_font_catalog::Os::MacOs, root: root.clone(), home: Some(root.join("home")), ..Default::default() };
    let user_fonts = root.join("home/Library/Fonts");
    std::fs::create_dir_all(user_fonts.join("Sub")).unwrap();
    std::fs::write(user_fonts.join("Sub/Sysfont-Regular.TTF"), renamed("SourceSans3-Regular.ttf")).unwrap();
    std::fs::write(user_fonts.join("Sysfont-Bold.ttf"), renamed("SourceSans3-Bold.ttf")).unwrap();
    let family = "DC Test Mac Reload";
    let path = user_fonts.join("MacReload.ttf");
    write_font(&path, &font_with_glyph(family, &['a'], 'W').unwrap(), 10);
    let db = FontDb::with_font_dirs(font_dirs_in(&env, None));
    assert_eq!(db.styles(FAMILY), ["Regular", "Bold"]);
    let found = db.face(FAMILY, "Regular");
    assert!(found.source.path().is_some_and(|p| p.starts_with(&user_fonts)), "loaded from {:?}", found.source.path());
    let before = db.face(family, "Regular");
    assert!(before.source.path().is_some_and(|p| p.starts_with(&user_fonts)));
    let wide = before.advance(before.glyph_for('a'));
    // Edited in place and installed again under the same name (#328).
    write_font(&path, &font_with_glyph(family, &['a'], 'i').unwrap(), 20);
    assert_eq!(db.face(family, "Regular").id(), before.id(), "a lookup alone doesn't read the file again");
    let reloaded = db.reload_fonts();
    assert!(reloaded.changed.contains(&path), "changed: {:?}", reloaded.changed);
    let after = db.face(family, "Regular");
    assert_ne!(after.id(), before.id());
    let narrow = after.advance(after.glyph_for('a'));
    assert!(narrow < wide, "the edited font sets 'a' as its i: {narrow} vs {wide}");
    // Removed.
    std::fs::remove_file(&path).unwrap();
    let reloaded = db.reload_fonts();
    assert!(reloaded.changed.contains(&path), "changed: {:?}", reloaded.changed);
    assert!(!db.has_family(family));
    assert_eq!(db.face(family, "Regular").family, FALLBACK_FAMILY);
    // Installed again under a new name in the same folder.
    let new_path = user_fonts.join("Sub/MacReload2.ttf");
    write_font(&new_path, &font_with_glyph(family, &['a'], 'W').unwrap(), 30);
    let reloaded = db.reload_fonts();
    assert_eq!(reloaded.changed, Vec::<PathBuf>::new(), "the new file was never read");
    assert!(db.has_family(family));
    let again = db.face(family, "Regular");
    assert_eq!(again.family, family);
    assert_eq!(again.source.path(), Some(new_path.as_path()));
    let _ = std::fs::remove_dir_all(&root);
}

/// Files the font store is still installing, or left by an interrupted install, sit in its
/// `.staging` folder and are not installed fonts.
#[test]
fn the_font_stores_staging_folder_is_not_scanned() {
    let root = std::env::temp_dir().join(format!("dc-sysfonts-staging-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store = root.join("craft-fonts");
    std::fs::create_dir_all(store.join(".staging")).unwrap();
    std::fs::create_dir_all(store.join("sysfont")).unwrap();
    std::fs::write(store.join(".staging/Sysfont-Bold.ttf"), renamed("SourceSans3-Bold.ttf")).unwrap();
    std::fs::write(store.join("sysfont/Sysfont-Regular.ttf"), renamed("SourceSans3-Regular.ttf")).unwrap();
    let db = FontDb::with_font_dirs(vec![store]);
    assert_eq!(db.styles(FAMILY), ["Regular"]);
    let _ = std::fs::remove_dir_all(&root);
}

/// This test's platform list: `None` stands for a failed list.
static FAILURE_LIST: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);

fn failure_listed() -> Option<Vec<PathBuf>> {
    FAILURE_LIST.lock().unwrap().clone()
}

/// A transient failed platform list keeps the cataloged and loaded platform fonts; a successful
/// empty list still deactivates them, and listing them again reads the file fresh.
#[test]
fn platform_list_failure_keeps_cataloged_and_loaded_fonts() {
    let root = std::env::temp_dir().join(format!("dc-sysfonts-failure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let service = root.join("service/.r");
    std::fs::create_dir_all(&service).unwrap();
    let path = service.join(".12345");
    std::fs::write(&path, renamed("SourceSans3-It.ttf")).unwrap();
    *FAILURE_LIST.lock().unwrap() = Some(vec![path.clone()]);
    let db = FontDb { font_files: failure_listed, ..FontDb::with_font_dirs(Vec::new()) };
    let face = db.face(FAMILY, "Italic");
    assert_eq!(face.family, FAMILY);
    assert_eq!(face.source.path(), Some(path.as_path()));
    let before = face.id();
    assert!(db.has_family(FAMILY) && has(&db.families(), FAMILY));
    assert!(db.scoped(0).family_infos().iter().any(|i| i.family == FAMILY));
    // A failed list is not an empty list: nothing is dropped, hidden or reported changed.
    *FAILURE_LIST.lock().unwrap() = None;
    let reloaded = db.reload_fonts();
    assert_eq!(reloaded.changed, Vec::<PathBuf>::new(), "an unchanged file isn't reported changed");
    assert!(db.has_family(FAMILY));
    let kept = db.face(FAMILY, "Italic");
    assert_eq!(kept.family, FAMILY);
    assert_eq!(kept.source.path(), Some(path.as_path()));
    assert_eq!(kept.id(), before, "the preserved face stays loaded");
    assert!(has(&db.families(), FAMILY));
    assert!(db.scoped(0).family_infos().iter().any(|i| i.family == FAMILY));
    // A successful empty list deactivates it.
    *FAILURE_LIST.lock().unwrap() = Some(Vec::new());
    assert_eq!(db.reload_fonts().changed, Vec::<PathBuf>::new());
    assert!(!db.has_family(FAMILY));
    assert!(!has(&db.families(), FAMILY));
    assert_eq!(db.face(FAMILY, "Italic").family, FALLBACK_FAMILY);
    // Reactivated: listed again, read fresh from the same unchanged file.
    *FAILURE_LIST.lock().unwrap() = Some(vec![path.clone()]);
    assert_eq!(db.reload_fonts().changed, Vec::<PathBuf>::new());
    assert!(db.has_family(FAMILY));
    let again = db.face(FAMILY, "Italic");
    assert_eq!(again.family, FAMILY);
    assert_eq!(again.source.path(), Some(path.as_path()));
    assert_ne!(again.id(), before, "reactivated font is read fresh");
    // A platform file removed while the list keeps failing is noticed (no folder mtime) and
    // recorded missing by the failed rescan, so the watcher goes quiet instead of looping.
    *FAILURE_LIST.lock().unwrap() = None;
    db.reload_fonts();
    assert!(!db.fonts_changed(), "quiet after the failed-list reload");
    std::fs::remove_file(&path).unwrap();
    assert!(db.fonts_changed(), "a removed platform file is noticed during a failed list");
    db.reload_fonts();
    assert!(!db.fonts_changed(), "a failed rescan records the missing file as None and goes quiet");
    write_font(&path, &renamed("SourceSans3-It.ttf"), 30);
    assert!(db.fonts_changed(), "the appearing platform file is noticed against a None stamp");
    *FAILURE_LIST.lock().unwrap() = Some(vec![path.clone()]);
    db.reload_fonts();
    assert!(!db.fonts_changed(), "quiet after the successful reload");
    *FAILURE_LIST.lock().unwrap() = None;
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(target_os = "macos")]
static HIDDEN_LIST: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);

#[cfg(target_os = "macos")]
fn hidden_listed() -> Option<Vec<PathBuf>> {
    HIDDEN_LIST.lock().unwrap().clone()
}

/// On macOS a complete, non-empty CoreText list is the visible set: an unlisted folder font is
/// missing from the font menu (family_infos) but still resolves, while an empty or failed list
/// hides nothing.
#[cfg(target_os = "macos")]
#[test]
fn macos_hidden_platform_fonts_are_resolvable_but_not_listed() {
    use crate::testing::font_with;
    let dir = std::env::temp_dir().join(format!("dc-sysfonts-hidden-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let a = "DC Hidden Listed";
    let b = "DC Hidden Unlisted";
    let a_path = dir.join("A.ttf");
    let b_path = dir.join("B.ttf");
    std::fs::write(&a_path, font_with(a, &['a']).unwrap()).unwrap();
    std::fs::write(&b_path, font_with(b, &['b']).unwrap()).unwrap();
    *HIDDEN_LIST.lock().unwrap() = Some(vec![a_path.clone()]);
    let db = FontDb { font_files: hidden_listed, ..FontDb::with_font_dirs(vec![dir.clone()]) };
    let listed = |infos: &[crate::FamilyInfo], family: &str| infos.iter().any(|i| i.family.eq_ignore_ascii_case(family));
    let infos = db.scoped(0).family_infos();
    assert!(listed(&infos, a), "listed family in menu");
    assert!(!listed(&infos, b), "unlisted family hidden from menu: {infos:?}");
    // Lookups still see the hidden family, loaded or not.
    let families = db.families();
    assert!(has(&families, a) && has(&families, b));
    assert!(db.has_family(b));
    assert_eq!(db.styles(b), ["Regular"]);
    let face = db.face(b, "Regular");
    assert_eq!(face.family, b);
    assert_eq!(face.source.path(), Some(b_path.as_path()));
    assert!(!listed(&db.scoped(0).family_infos(), b), "hidden loaded face stays out of the menu");
    // A failed list keeps the previous visibility filter for known paths: b stays hidden but
    // resolvable, while a font installed during the failure is visible.
    *HIDDEN_LIST.lock().unwrap() = None;
    let c = "DC Hidden New During Failure";
    let c_path = dir.join("C.ttf");
    std::fs::write(&c_path, font_with(c, &['c']).unwrap()).unwrap();
    db.reload_fonts();
    let infos = db.scoped(0).family_infos();
    assert!(listed(&infos, a) && !listed(&infos, b), "failed list keeps the hidden family hidden: {infos:?}");
    assert!(listed(&infos, c), "a font installed during the failure is visible: {infos:?}");
    assert!(db.has_family(b));
    assert_eq!(db.face(b, "Regular").family, b);
    assert_eq!(db.face(c, "Regular").source.path(), Some(c_path.as_path()));
    // Listed by name: visible again.
    *HIDDEN_LIST.lock().unwrap() = Some(vec![a_path.clone(), b_path.clone()]);
    db.reload_fonts();
    let infos = db.scoped(0).family_infos();
    assert!(listed(&infos, a) && listed(&infos, b), "both listed: {infos:?}");
    // Hidden again, then an empty list hides nothing.
    *HIDDEN_LIST.lock().unwrap() = Some(vec![a_path.clone()]);
    db.reload_fonts();
    let infos = db.scoped(0).family_infos();
    assert!(listed(&infos, a) && !listed(&infos, b), "only a listed: {infos:?}");
    *HIDDEN_LIST.lock().unwrap() = Some(Vec::new());
    db.reload_fonts();
    let infos = db.scoped(0).family_infos();
    assert!(listed(&infos, a) && listed(&infos, b), "empty list hides nothing: {infos:?}");
    // A failed list hides nothing either (nothing was filtered before it).
    *HIDDEN_LIST.lock().unwrap() = None;
    db.reload_fonts();
    let infos = db.scoped(0).family_infos();
    assert!(listed(&infos, a) && listed(&infos, b), "failed list hides nothing: {infos:?}");
    *HIDDEN_LIST.lock().unwrap() = None;
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(target_os = "macos")]
static VISIBLE_PREF_LIST: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);

#[cfg(target_os = "macos")]
fn visible_pref_listed() -> Option<Vec<PathBuf>> {
    VISIBLE_PREF_LIST.lock().unwrap().clone()
}

/// When a family/style has a hidden old copy and a visible new one, the visible file loads first,
/// and a reload drops the hidden old face (without reporting it changed).
#[cfg(target_os = "macos")]
#[test]
fn visible_copy_of_a_family_loads_before_a_hidden_one() {
    use crate::testing::font_with_glyph;
    let dir = std::env::temp_dir().join(format!("dc-sysfonts-visible-pref-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let family = "DC Test Visible Pref";
    let old_path = dir.join("AOld.ttf");
    let new_path = dir.join("ZNew.ttf");
    write_font(&old_path, &font_with_glyph(family, &['a'], 'W').unwrap(), 10);
    write_font(&new_path, &font_with_glyph(family, &['a'], 'i').unwrap(), 10);
    // Both visible: the path order loads the old copy first.
    *VISIBLE_PREF_LIST.lock().unwrap() = Some(vec![old_path.clone(), new_path.clone()]);
    let db = FontDb { font_files: visible_pref_listed, ..FontDb::with_font_dirs(vec![dir.clone()]) };
    let both = db.face(family, "Regular");
    assert_eq!(both.source.path(), Some(old_path.as_path()));
    let wide = both.advance(both.glyph_for('a'));
    // Relist only the new copy: the hidden old face is dropped (not reported changed), and the
    // new copy resolves and sets 'a' narrow.
    *VISIBLE_PREF_LIST.lock().unwrap() = Some(vec![new_path.clone()]);
    let reloaded = db.reload_fonts();
    assert_eq!(reloaded.changed, Vec::<PathBuf>::new(), "the hidden old file is unchanged, not reported changed");
    let after = db.face(family, "Regular");
    assert_eq!(after.source.path(), Some(new_path.as_path()));
    assert_ne!(after.id(), both.id());
    let narrow = after.advance(after.glyph_for('a'));
    assert!(narrow < wide, "the visible copy sets 'a' as its i: {narrow} vs {wide}");
    // A fresh database with only the new copy visible loads it first.
    let fresh = FontDb { font_files: visible_pref_listed, ..FontDb::with_font_dirs(vec![dir.clone()]) };
    let loaded = fresh.face(family, "Regular");
    assert_eq!(loaded.source.path(), Some(new_path.as_path()));
    *VISIBLE_PREF_LIST.lock().unwrap() = None;
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(target_os = "macos")]
static MIXED_STYLE_LIST: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);

#[cfg(target_os = "macos")]
fn mixed_style_listed() -> Option<Vec<PathBuf>> {
    MIXED_STYLE_LIST.lock().unwrap().clone()
}

/// A family with a visible Regular and a hidden Black style shows only Regular in menus/styles
/// while the hidden Black still resolves by name, and style linking only picks visible styles.
#[cfg(target_os = "macos")]
#[test]
fn mixed_visible_and_hidden_family_styles_hide_the_hidden_ones() {
    use crate::testing::{font_with_wws, with_table_u16};
    let dir = std::env::temp_dir().join(format!("dc-sysfonts-mixed-styles-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let family = "DC Mixed Style Family";
    let regular_path = dir.join("Regular.ttf");
    let black_path = dir.join("Black.ttf");
    std::fs::write(&regular_path, font_with_wws(family, "Regular", family, "Regular", &['a']).unwrap()).unwrap();
    let black_bytes = with_table_u16(font_with_wws(family, "Black", family, "Black", &['a']).unwrap(), b"OS/2", 4, 900).unwrap();
    std::fs::write(&black_path, black_bytes).unwrap();
    *MIXED_STYLE_LIST.lock().unwrap() = Some(vec![regular_path.clone()]);
    let db = FontDb { font_files: mixed_style_listed, ..FontDb::with_font_dirs(vec![dir.clone()]) };
    assert!(db.scoped(0).family_infos().iter().any(|i| i.family == family));
    assert_eq!(db.styles(family), ["Regular"], "only the visible style is listed");
    // Hidden Black resolves by explicit name with its own weight/slant, while menus hide it.
    assert!(db.scoped(0).has_style(family, "Black"));
    assert_eq!(db.traits_of(family, "Black"), (900.0, false));
    assert_ne!(db.traits_of(family, "Black").0, db.traits_of(family, "Regular").0, "Black differs from Regular");
    assert_eq!(db.styles(family), ["Regular"], "hidden style stays out of styles");
    // Force the hidden style to load; it still resolves, but menus keep hiding it.
    let black = db.face(family, "Black");
    assert_eq!(black.family, family);
    assert_eq!(black.source.path(), Some(black_path.as_path()));
    assert!(db.scoped(0).has_style(family, "Black"));
    assert_eq!(db.traits_of(family, "Black"), (900.0, false));
    assert_eq!(db.styles(family), ["Regular"], "hidden loaded style stays out of styles");
    assert_eq!(db.face(family, "Black").source.path(), Some(black_path.as_path()));
    // Style linking only picks among visible styles: no visible bold exists.
    assert_eq!(db.linked_style(family, "Regular", Some(true), None), None, "hidden Black is not linked");
    assert_eq!(db.linked_style(family, "Regular", None, None), Some("Regular".to_string()));
    *MIXED_STYLE_LIST.lock().unwrap() = None;
    let _ = std::fs::remove_dir_all(&dir);
}

static CHANGE_LIST: std::sync::Mutex<Option<Vec<PathBuf>>> = std::sync::Mutex::new(None);

fn change_listed() -> Option<Vec<PathBuf>> {
    CHANGE_LIST.lock().unwrap().clone()
}

/// The cheap change checks notice folder additions/edits/removals, a cataloged file edit, and a
/// changed platform list, and go quiet after a reload; a failed platform list is not a change.
#[test]
fn fonts_changed_notices_dir_file_and_platform_changes() {
    use crate::testing::{font_with, font_with_glyph};
    let root = std::env::temp_dir().join(format!("dc-sysfonts-changed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("fonts");
    std::fs::create_dir_all(&dir).unwrap();
    let service = root.join("service/.r");
    std::fs::create_dir_all(&service).unwrap();
    let service_one = service.join(".11111");
    let service_two = service.join(".22222");
    std::fs::write(&service_one, renamed("SourceSans3-It.ttf")).unwrap();
    std::fs::write(&service_two, font_with("DC Test Service Two", &['a']).unwrap()).unwrap();
    *CHANGE_LIST.lock().unwrap() = Some(vec![service_one.clone()]);
    let db = FontDb { font_files: change_listed, ..FontDb::with_font_dirs(vec![dir.clone()]) };
    db.load_system_fonts();
    assert!(!db.fonts_changed(), "nothing changed since the scan");
    assert!(!db.platform_fonts_changed(), "the list matches the scan");
    // New file in the folder.
    let family = "DC Test Change";
    let path = dir.join("Change.ttf");
    write_font(&path, &font_with(family, &['a']).unwrap(), 10);
    assert!(db.fonts_changed(), "a new file changes its folder");
    db.reload_fonts();
    assert!(!db.fonts_changed(), "quiet after reload");
    // Loaded font edited in place with a future mtime.
    let before = db.face(family, "Regular");
    write_font(&path, &font_with_glyph(family, &['a'], 'i').unwrap(), 20);
    assert!(db.fonts_changed(), "an edited installed file is noticed");
    db.reload_fonts();
    assert!(!db.fonts_changed(), "quiet after reload");
    let after = db.face(family, "Regular");
    assert_ne!(after.id(), before.id(), "the edited file is read again");
    // Removed file.
    std::fs::remove_file(&path).unwrap();
    assert!(db.fonts_changed(), "a removed file is noticed");
    db.reload_fonts();
    assert!(!db.fonts_changed(), "quiet after reload");
    // Platform list changed to a different file.
    *CHANGE_LIST.lock().unwrap() = Some(vec![service_two.clone()]);
    assert!(db.platform_fonts_changed(), "a different platform list is noticed");
    db.reload_fonts();
    assert!(!db.platform_fonts_changed(), "quiet after reload");
    // A failed platform list is not a change.
    *CHANGE_LIST.lock().unwrap() = None;
    assert!(!db.platform_fonts_changed(), "a failed list is not a change");
    // A fresh database whose first platform list failed recognizes a later non-empty list as a
    // change so a watcher can recover the platform-listed fonts.
    let fresh = FontDb { font_files: change_listed, ..FontDb::with_font_dirs(Vec::new()) };
    fresh.load_system_fonts();
    assert!(!fresh.platform_fonts_changed(), "no recorded list and current failure: no change");
    *CHANGE_LIST.lock().unwrap() = Some(Vec::new());
    assert!(!fresh.platform_fonts_changed(), "empty list after a failed one: no change");
    *CHANGE_LIST.lock().unwrap() = Some(vec![service_one.clone()]);
    assert!(fresh.platform_fonts_changed(), "non-empty list after a failed one: change");
    fresh.reload_fonts();
    assert!(!fresh.platform_fonts_changed(), "quiet after reload");
    *CHANGE_LIST.lock().unwrap() = None;
    let _ = std::fs::remove_dir_all(&root);
}
