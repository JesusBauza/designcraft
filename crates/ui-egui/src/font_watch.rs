//! Automatic detection of fonts installed, edited, removed or toggled in font managers while the
//! app runs: a cheap metadata check every 2 s and the CoreText/platform font list every 60 s. When
//! something changed the font database reloads off the interface thread, bumps an epoch, and wakes
//! the window; the UI recomposes open documents when it sees the epoch move. An explicit
//! `font.reload` — from the command hook or nested inside an engine-run script — advances the same
//! epoch (see [`note_font_reload`]), so automatic, explicit and nested reloads refresh the UI
//! caches: the font-menu metadata, previews and kind cache reset on the epoch, and the installed
//! UI fallback faces are invalidated. On the web the watcher is absent and the epoch stays 0.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Mutex, PoisonError};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant};

#[cfg(not(target_arch = "wasm32"))]
const CHECK_EVERY: Duration = Duration::from_secs(2);
#[cfg(not(target_arch = "wasm32"))]
const PLATFORM_EVERY: Duration = Duration::from_secs(60);

#[cfg(not(target_arch = "wasm32"))]
static RELOADED_EPOCH: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static RUNNING: AtomicBool = AtomicBool::new(false);
/// Whether the automatic watcher was started in this process (never in tests, and absent on the
/// web): gates the epoch sync so a global epoch bump from one test's explicit reload does not
/// recompose other tests' apps.
#[cfg(not(target_arch = "wasm32"))]
static WATCHING: AtomicBool = AtomicBool::new(false);
#[cfg(not(target_arch = "wasm32"))]
static WAKE: Mutex<Option<egui::Context>> = Mutex::new(None);

/// Whether the automatic font watcher runs in this process. Always false on the web.
pub(crate) fn watching() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        WATCHING.load(Ordering::Acquire)
    }
    #[cfg(target_arch = "wasm32")]
    {
        false
    }
}

/// The number of font reloads (automatic and explicit) completed since the process started.
pub fn reloaded_epoch() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        RELOADED_EPOCH.load(Ordering::Acquire)
    }
    #[cfg(target_arch = "wasm32")]
    {
        0
    }
}

/// Advance the reload epoch for an explicit or nested `font.reload` and return the new epoch
/// (0 on the web), so the UI caches refresh the same way as after an automatic reload.
pub(crate) fn note_font_reload() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        RELOADED_EPOCH.fetch_add(1, Ordering::Release) + 1
    }
    #[cfg(target_arch = "wasm32")]
    {
        0
    }
}

/// Whether a watch tick should reload fonts: a cheap folder/file change, or (when the platform list
/// is due) a changed platform font list.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn watch_tick(db: &designcraft_fonts::FontDb, platform_due: bool) -> bool {
    db.fonts_changed() || (platform_due && db.platform_fonts_changed())
}

/// Start watching for font changes on a background thread, waking `ctx` when fonts reload. One
/// thread per process; each call stores the latest context so a new window still wakes. A no-op on
/// wasm.
pub fn start_font_watch(ctx: egui::Context) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        WATCHING.store(true, Ordering::Release);
        *WAKE.lock().unwrap_or_else(PoisonError::into_inner) = Some(ctx);
        if RUNNING.swap(true, Ordering::AcqRel) {
            return;
        }
        let spawned = std::thread::Builder::new().name("font-watch".into()).spawn(|| {
            let mut last_platform = Instant::now();
            loop {
                std::thread::sleep(CHECK_EVERY);
                let platform_due = last_platform.elapsed() >= PLATFORM_EVERY;
                if platform_due {
                    last_platform = Instant::now();
                }
                let db = designcraft_fonts::FontDb::global();
                if watch_tick(db, platform_due) {
                    let reloaded = db.reload_fonts();
                    log::debug!("automatic font reload: {} cataloged, {} changed", reloaded.cataloged, reloaded.changed.len());
                    RELOADED_EPOCH.fetch_add(1, Ordering::Release);
                    let wake = WAKE.lock().unwrap_or_else(PoisonError::into_inner).clone();
                    if let Some(ctx) = wake {
                        ctx.request_repaint();
                    }
                }
            }
        });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::Release);
            log::warn!("could not start the font watcher; fonts reload on Type › Reload Fonts");
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = ctx;
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{DesignApp, Services};
    use designcraft_engine::Session;
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn watch_tick_reports_folder_changes_and_quiet_after_reload() {
        use designcraft_fonts::FontDb;
        use designcraft_fonts::testing::font_with;

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("one.ttf"), font_with("DC Watch", &['a']).unwrap()).unwrap();
        let db = FontDb::with_font_dirs(vec![dir.path().to_path_buf()]);
        db.load_system_fonts();
        assert!(!watch_tick(&db, false), "nothing changed since the scan");
        std::fs::write(dir.path().join("two.ttf"), font_with("DC Watch Two", &['b']).unwrap()).unwrap();
        assert!(watch_tick(&db, false), "a new font file changes its folder");
        db.reload_fonts();
        assert!(!watch_tick(&db, false), "quiet after reload");
    }

    #[test]
    fn syncing_a_reloaded_epoch_recomposes_without_an_edit() {
        let mut app = DesignApp::new_for_panel_tests(Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Some text here."})).unwrap();
        let st = app.session.doc().unwrap();
        let (revision, undo, doc) = (st.revision, st.history.undo.len(), Arc::clone(&st.doc));
        let cache = Arc::clone(&app.session.cache);
        let ctx = egui::Context::default();
        app.sync_reloaded_fonts_to(1, &ctx);
        assert!(!Arc::ptr_eq(&cache, &app.session.cache), "the layout composed with the old fonts is let go");
        let st = app.session.doc().unwrap();
        assert_ne!(st.revision, revision, "the canvas draws the document again");
        assert_eq!(st.history.undo.len(), undo, "recomposing fonts isn't an edit");
        assert!(Arc::ptr_eq(&st.doc, &doc), "the document content is untouched");
        // Syncing the same epoch again does nothing.
        let (revision, cache) = (st.revision, Arc::clone(&app.session.cache));
        app.sync_reloaded_fonts_to(1, &ctx);
        assert_eq!(app.session.doc().unwrap().revision, revision, "the same epoch is not synced twice");
        assert!(Arc::ptr_eq(&cache, &app.session.cache), "the cache is kept for an unchanged epoch");
    }

    #[test]
    fn explicit_font_reload_advances_the_epoch_and_refreshes_ui_caches() {
        let mut app = DesignApp::new_for_panel_tests(Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        app.fonts_system = true;
        let before = reloaded_epoch();
        app.run("font.reload", json!({})).unwrap();
        let first = app.fonts_reload_epoch;
        assert!(first > before, "explicit reload advances the epoch");
        assert!(reloaded_epoch() >= first, "the app recorded an epoch the global reached");
        assert!(!app.fonts_system, "installed UI fallback faces are re-read on retry");
        assert_eq!(app.fonts_session_generation, app.session.font_reload_generation());
        // The command already recomposed: syncing its epoch again is a no-op.
        let (revision, cache) = (app.session.doc().unwrap().revision, Arc::clone(&app.session.cache));
        app.sync_reloaded_fonts_to(first, &egui::Context::default());
        assert_eq!(app.session.doc().unwrap().revision, revision, "no second recompose");
        assert!(Arc::ptr_eq(&cache, &app.session.cache), "the cache is kept");
        // A second explicit reload advances the epoch again.
        app.run("font.reload", json!({})).unwrap();
        let second = app.fonts_reload_epoch;
        assert!(second > first, "each explicit reload advances the epoch");
        assert!(reloaded_epoch() >= second);
        assert!(!app.fonts_system);
    }

    #[test]
    fn nested_engine_font_reload_refreshes_ui_caches_without_recomposing_twice() {
        let mut app = DesignApp::new_for_panel_tests(Session::new(), Services::default());
        app.run("file.new", json!({})).unwrap();
        app.run("frame.create", json!({"rect": [72, 72, 400, 300], "content": "text", "text": "Some text here."})).unwrap();
        app.fonts_system = true;
        // The app has composed for the current watcher epoch before the nested reload runs.
        let epoch = reloaded_epoch();
        app.fonts_reload_epoch = epoch;
        let generation = app.session.font_reload_generation();
        // An engine-run reload (as `script.run` issues it) bypasses the DesignApp::run hook.
        app.session.execute("font.reload", &json!({})).unwrap();
        let bumped = app.session.font_reload_generation();
        assert_ne!(bumped, generation, "the engine reload bumped the session generation");
        let revision = app.session.doc().unwrap().revision;
        app.sync_reloaded_fonts_to(epoch, &egui::Context::default());
        assert_eq!(app.fonts_session_generation, bumped, "the session generation is recorded");
        assert!(app.fonts_reload_epoch > epoch, "the UI epoch advanced");
        assert!(!app.fonts_system, "installed UI fallback faces are re-read on retry");
        assert_eq!(app.session.doc().unwrap().revision, revision, "the command recomposed once; sync does not recompose again");
        // The next sync sees nothing new.
        let recorded = app.fonts_reload_epoch;
        app.sync_reloaded_fonts_to(recorded, &egui::Context::default());
        assert_eq!(app.fonts_reload_epoch, recorded, "the reload is not refreshed twice");
        assert_eq!(app.session.doc().unwrap().revision, revision);
    }
}
