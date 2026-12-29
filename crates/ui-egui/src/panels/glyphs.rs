//! Glyphs panel: every character of a font in a grid, filtered by category (Entire Font, Alternates, …). Click a cell
//! to select it and show its name and code point; double-click it (or press Enter or Space on it) to insert it at the
//! text cursor, or load it in Find/Change from the cell's context menu. The panel and Find/Change's glyph chooser use
//! the framework grid.

use std::collections::HashSet;

use egui::{Sense, vec2};
use serde_json::json;

use crate::DesignApp;
use crate::theme::Tokens;

const CELL: f32 = 30.0;
/// Characters shown at most (the rest via the search field).
const MAX: usize = 1200;

/// One cell of a glyph category: its character, the glyph id drawn, and the OpenType feature that substitutes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GlyphCell {
    pub(crate) ch: char,
    pub(crate) gid: u32,
    pub(crate) feature: Option<String>,
}

/// A category of the Glyphs panel's chooser: the whole font, or the characters that a feature substitutes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GlyphCategory {
    pub(crate) id: String,
    /// English i18n key, translated where shown.
    pub(crate) label: &'static str,
    pub(crate) cells: Vec<GlyphCell>,
}

/// A glyph a grid reports as selected or picked: its base character and the feature that substitutes it, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GlyphPick {
    pub(crate) ch: char,
    pub(crate) feature: Option<String>,
}

#[derive(Clone)]
struct State {
    family: String,
    style: String,
    query: String,
    /// The id of the category chooser's pick: "entire" shows the whole font.
    filter: String,
    recent: Vec<GlyphPick>,
    /// The glyph last selected: the info line shows its name, code point and feature when it has one.
    selected: Option<GlyphPick>,
    /// The character whose context menu is open.
    context: Option<char>,
}

impl Default for State {
    fn default() -> Self {
        State {
            family: String::new(),
            style: String::new(),
            query: String::new(),
            filter: "entire".to_owned(),
            recent: Vec::new(),
            selected: None,
            context: None,
        }
    }
}

/// Words of a character name that stay in capitals: acronyms.
const ACRONYMS: [&str; 2] = ["CJK", "APL"];

/// The name of `c` in the Unicode character database, in words ("Latin Small Letter A"); empty when it has none. A word
/// is capitalised after a space or a hyphen; acronyms and code points in a name ("CJK Unified Ideograph-4E00") stay as
/// the database has them.
pub(crate) fn glyph_name(c: char) -> String {
    let Some(name) = unicode_names2::name(c) else { return String::new() };
    let name = name.to_string();
    let mut out = String::with_capacity(name.len());
    for word in name.split_inclusive(['-', ' ']) {
        let (text, sep) = word.split_at(word.trim_end_matches(['-', ' ']).len());
        let keep = ACRONYMS.contains(&text) || text.chars().any(|ch| ch.is_ascii_digit());
        if keep {
            out.push_str(text);
        } else {
            let mut cs = text.chars();
            out.extend(cs.next());
            out.push_str(&cs.as_str().to_lowercase());
        }
        out.push_str(sep);
    }
    out
}

/// "Name — U+0041" for the tooltip and the info line (the code point alone when the character has no name).
fn glyph_label(language: &str, c: char) -> String {
    match glyph_name(c) {
        n if n.is_empty() => format!("U+{:04X}", u32::from(c)),
        n => crate::i18n::tr(language, "{name} — U+{code}").replace("{name}", &n).replace("{code}", &format!("{:04X}", u32::from(c))),
    }
}

/// The info line of a selected glyph: its character label and, when a feature substitutes it, the feature tag.
fn glyph_pick_label(language: &str, pick: &GlyphPick) -> String {
    let base = glyph_label(language, pick.ch);
    match &pick.feature {
        Some(feature) => format!("{base} — {feature}"),
        None => base,
    }
}

// Only this panel's style, query and recent action faces. The exported grid and shared family
// chooser remain unchanged and retain their own future SDK migration boundary.
fn panel_style(ui: &mut egui::Ui, language: &str, family: &str, current: &mut String, styles: Vec<String>) {
    use craft_ui_widgets::contract::{Bind, Entry, Props as _, Show as _};
    use craft_ui_widgets::pickers::Select;

    let label = crate::i18n::tr(language, "Font Style");
    let entries: Vec<_> = styles.into_iter().map(|style| Entry::new(style.clone(), style)).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(80.0, 24.0), Sense::hover());
    let placeholder = current.clone();
    Select::new(label, Bind::bound(current), &entries).id_salt(("glyph_style", family)).placeholder(placeholder).tooltip(label).show_at(ui, rect);
}

fn panel_filter(ui: &mut egui::Ui, language: &str, current: &mut String, categories: &[GlyphCategory]) {
    use craft_ui_widgets::contract::{Bind, Entry, Props as _, Show as _};
    use craft_ui_widgets::pickers::Select;

    let label = crate::i18n::tr(language, "Show");
    let entries: Vec<_> = categories.iter().map(|category| Entry::new(category.id.clone(), crate::i18n::tr(language, category.label))).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().max(80.0), 24.0), Sense::hover());
    let placeholder = current.clone();
    Select::new(label, Bind::bound(current), &entries).id_salt("glyph_filter").placeholder(placeholder).tooltip(label).show_at(ui, rect);
}

fn panel_query(ui: &mut egui::Ui, language: &str, query: &mut String) {
    use craft_theme::ControlSize;
    use craft_ui_widgets::contract::{Bind, Props as _, Show as _};
    use craft_ui_widgets::text::TextField;

    let label = crate::i18n::tr(language, "Search: character or U+code");
    TextField::new(label, Bind::bound(query))
        .keeps_on_escape()
        .limit(None)
        .id_salt("glyph_query")
        .placeholder(label)
        .tooltip(label)
        .size(ControlSize::Sm)
        .sizing(craft_ui_widgets::contract::Sizing::FillWidth)
        .show(ui);
}

fn recent_name(language: &str, pick: &GlyphPick) -> String {
    let base = format!("{}: {} (U+{:04X})", crate::i18n::tr(language, "Insert"), pick.ch, u32::from(pick.ch));
    match &pick.feature {
        Some(feature) => format!("{base} — {feature}"),
        None => base,
    }
}

fn panel_recent(ui: &mut egui::Ui, language: &str, target: &Option<String>, pick: &GlyphPick) -> bool {
    use craft_theme::ControlSize;
    use craft_ui_widgets::buttons::Button;
    use craft_ui_widgets::contract::{Props as _, Show as _};

    let button =
        Button::new(recent_name(language, pick)).painted(pick.ch.to_string()).tooltip(glyph_pick_label(language, pick)).size(ControlSize::Sm);
    match &pick.feature {
        Some(feature) => button.id_salt(("glyph_recent", target, pick.ch, feature.as_str())).show(ui).clicked(),
        None => button.id_salt(("glyph_recent", target, pick.ch)).show(ui).clicked(),
    }
}

pub fn show(app: &mut DesignApp, ui: &mut egui::Ui) {
    use craft_ui_widgets::runtime::env::{Direction, with_env};

    let direction = if crate::i18n::is_rtl(&app.ui.language) { Direction::Rtl } else { Direction::Ltr };
    with_env(ui, |scope| scope.direction = Some(direction), |ui| show_contents(app, ui));
}

/// The panel on the framework: the font and style choosers in a row, the search field, the recently used characters,
/// and the glyph grid in a framework scroll area.
fn show_contents(app: &mut DesignApp, ui: &mut egui::Ui) {
    use craft_ui_widgets::contract::{Props as _, Show as _, ShowContainer as _, Sizing};
    use craft_ui_widgets::display::{Shade, Text};
    use craft_ui_widgets::layout_components::{Row, Stack};
    use craft_ui_widgets::style::TypeRole;

    let target = app.session.active().map(|st| format!("{:?}", (st.uid, st.identity_epoch, &st.selection.text, &st.selection.cells)));
    let id = egui::Id::unique("glyphs_panel");
    let mut st: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    default_font(app, &mut st);
    let lang = app.ui.language.clone();
    let (db, scope) = (super::fonts(app), super::font_scope(app));
    let face_before = (st.family.clone(), st.style.clone(), st.query.clone(), st.filter.clone());
    let mut insert: Option<GlyphPick> = None;
    let mut load: Option<char> = None;
    let mut count = 0;
    Stack::new().id_salt("glyphs").fill_width().show(ui, |ui, _| {
        Row::new().id_salt("glyph_font").show(ui, |ui, _| {
            if let Some(f) = super::font_combo(app, ui, "glyph_family", &st.family, egui::vec2(140.0, 24.0)) {
                st.style = f.style.clone().or_else(|| db.styles(&f.family).into_iter().next()).unwrap_or_else(|| "Regular".into());
                st.family = f.family;
            }
            panel_style(ui, &lang, &st.family, &mut st.style, db.styles(&st.family));
        });
        let categories = glyph_categories(ui.ctx(), &db, scope, &st.family, &st.style);
        if !categories.iter().any(|category| category.id == st.filter) {
            st.filter = "entire".to_owned();
        }
        Row::new().id_salt("glyph_filter_row").show(ui, |ui, _| {
            panel_filter(ui, &lang, &mut st.filter, &categories);
        });
        panel_query(ui, &lang, &mut st.query);
        // A menu asked for in another face, filter or search names a cell this grid no longer shows.
        if face_before != (st.family.clone(), st.style.clone(), st.query.clone(), st.filter.clone()) {
            st.context = None;
        }
        let q = st.query.trim().to_string();
        if !st.recent.is_empty() {
            Row::new().id_salt("glyph_recent").wrap(true).show(ui, |ui, _| {
                Text::new(crate::i18n::tr(&lang, "Recently Used").to_owned()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                for pick in st.recent.clone() {
                    if panel_recent(ui, &lang, &target, &pick) {
                        insert = Some(pick.clone());
                        st.selected = Some(pick);
                    }
                }
            });
        }
        let face = FaceQuery::new(&st.family, &st.style, &q).with_filter(&st.filter);
        let grid = framework_grid(ui, &lang, &db, scope, face, GridOptions { max_height: 320.0, context_menu: true, pick_on_click: false });
        let (picked, selected, shown) = (grid.picked, grid.selected, grid.count);
        if let Some(selection) = selected {
            st.selected = Some(selection);
        }
        if let Some(pick) = &picked {
            st.selected = Some(pick.clone());
        }
        if insert.is_none() {
            insert = picked;
        }
        count = shown;
        if grid.context_requested {
            st.context = grid.context;
        }
        if let Some(response) = &grid.response {
            use craft_ui_widgets::contract::Trigger;
            use craft_ui_widgets::menu::{Menu, MenuItem};
            let _ = Menu::new(crate::i18n::tr(&lang, "Glyph").to_owned()).id_salt("glyph_cell_menu").opened_by(response, Trigger::Context).show(
                ui,
                |ui, _| {
                    if MenuItem::new(crate::i18n::tr(&lang, "Load Glyph In Find").to_owned())
                        .id_salt("load_glyph_in_find")
                        .enabled(st.context.is_some())
                        .show(ui)
                        .ran
                    {
                        load = st.context;
                    }
                },
            );
        }
        let info = st
            .selected
            .as_ref()
            .map_or_else(|| crate::i18n::tr(&lang, "Click a glyph to see its name and code point").to_owned(), |pick| glyph_pick_label(&lang, pick));
        let info = Text::new(info).role(TypeRole::Caption).sizing(Sizing::FillWidth).show(ui);
        // A change of the selected glyph is announced.
        ui.ctx().accesskit_node_builder(info.id, |b| b.set_live(egui::accesskit::Live::Polite));
        Text::new(crate::i18n::tr(&lang, "{count} glyphs — double-click to insert at the text cursor").replace("{count}", &shown.to_string()))
            .role(TypeRole::Caption)
            .shade(Shade::Muted)
            .sizing(Sizing::FillWidth)
            .show(ui);
    });
    let _ = count;
    // Room under the footer line, so the panel does not end at the window's edge.
    ui.add_space(8.0);
    if let Some(pick) = insert {
        let mut params = json!({"text": pick.ch.to_string(), "raw": true});
        if let Some(feature) = &pick.feature {
            params["features"] = json!([feature]);
        }
        match app.run("text.insert", params) {
            Ok(_) => {
                st.recent.retain(|x| x != &pick);
                st.recent.insert(0, pick);
                st.recent.truncate(12);
            }
            Err(e) => app.status_error("Glyphs", e),
        }
    }
    if let Some(c) = load
        && let Err(e) = app.run("app.loadGlyphInFind", json!({"char": c.to_string(), "family": st.family, "style": st.style}))
    {
        app.status_error("Glyphs", e);
    }
    ui.data_mut(|d| d.insert_temp(id, st));
}

/// The font at the text cursor, until the user chooses another.
fn default_font(app: &mut DesignApp, st: &mut State) {
    if st.family.is_empty() {
        let a = super::text_attrs(app);
        st.family = a
            .as_ref()
            .and_then(|a| a["chars"]["fontFamily"].as_str().map(str::to_string))
            .unwrap_or_else(|| designcraft_fonts::DEFAULT_FAMILY.into());
        st.style = a.as_ref().and_then(|a| a["chars"]["fontStyle"].as_str().map(str::to_string)).unwrap_or_else(|| "Regular".into());
    }
}

/// Capacity of the glyph category cache: recently shown faces kept in egui's temp data.
const GLYPH_CATEGORY_CACHE_CAPACITY: usize = 4;

/// A small least-recently-used cache of built glyph categories, most recently used first.
#[derive(Clone, Default)]
struct GlyphCategoryCache {
    entries: Vec<((String, String, u32, u64), std::sync::Arc<Vec<GlyphCategory>>)>,
}

impl GlyphCategoryCache {
    /// The categories cached for `key`, moved to the front when found.
    fn get(&mut self, key: &(String, String, u32, u64)) -> Option<std::sync::Arc<Vec<GlyphCategory>>> {
        let at = self.entries.iter().position(|(entry, _)| entry == key)?;
        let entry = self.entries.remove(at);
        let categories = entry.1.clone();
        self.entries.insert(0, entry);
        Some(categories)
    }

    /// Stores `categories` at the front for `key`, dropping the least recently used faces past capacity.
    fn insert(&mut self, key: (String, String, u32, u64), categories: std::sync::Arc<Vec<GlyphCategory>>) {
        if let Some(at) = self.entries.iter().position(|(entry, _)| entry == &key) {
            self.entries.remove(at);
        }
        self.entries.insert(0, (key, categories));
        self.entries.truncate(GLYPH_CATEGORY_CACHE_CAPACITY);
    }
}

/// The categories of font `family` `style`, cached in egui's temp data until the face, scope or font reload epoch
/// changes.
fn glyph_categories(
    ctx: &egui::Context,
    db: &designcraft_fonts::ScopedFonts<'_>,
    scope: u32,
    family: &str,
    style: &str,
) -> std::sync::Arc<Vec<GlyphCategory>> {
    let cache_id = egui::Id::unique("glyph_categories_cache");
    let key = (family.to_owned(), style.to_owned(), scope, crate::font_watch::reloaded_epoch());
    if let Some(categories) = ctx.data_mut(|d| d.get_temp_mut_or_default::<GlyphCategoryCache>(cache_id).get(&key)) {
        return categories;
    }
    let categories = std::sync::Arc::new(build_categories(db, family, style));
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<GlyphCategoryCache>(cache_id).insert(key, categories.clone());
    });
    categories
}

/// The cells of a category: entries whose feature is in `tags` (a subsequence of the master tag order), deduplicated
/// by (character, glyph id), keeping the first entry in category tag order.
fn category_cells(entries: &[designcraft_fonts::AlternateGlyph], tags: &[String]) -> Vec<GlyphCell> {
    let rank = |tag: &str| tags.iter().position(|candidate| candidate == tag).unwrap_or(usize::MAX);
    let mut kept: Vec<&designcraft_fonts::AlternateGlyph> = entries.iter().filter(|entry| tags.contains(&entry.feature)).collect();
    kept.sort_by_key(|entry| (entry.ch, rank(&entry.feature)));
    let mut seen = HashSet::new();
    kept.into_iter()
        .filter(|entry| seen.insert((entry.ch, entry.gid)))
        .map(|entry| GlyphCell { ch: entry.ch, gid: entry.gid, feature: Some(entry.feature.clone()) })
        .collect()
}

/// The categories a face offers: Entire Font first, then each category whose feature tags the face offers and that
/// substitutes at least one character.
fn build_categories(db: &designcraft_fonts::ScopedFonts<'_>, family: &str, style: &str) -> Vec<GlyphCategory> {
    let face = db.face(family, style);
    let mut categories = vec![GlyphCategory {
        id: "entire".to_owned(),
        label: "Entire Font",
        cells: face.chars().into_iter().filter(|(ch, _)| !ch.is_control()).map(|(ch, gid)| GlyphCell { ch, gid, feature: None }).collect(),
    }];
    let offered = designcraft_fonts::font_features(&face).tags;
    let mut master: Vec<String> = ["salt", "aalt", "swsh", "titl", "calt", "hist", "jalt"].map(str::to_owned).to_vec();
    master.extend((1..=20).map(|n| format!("ss{n:02}")));
    master.extend(["smcp", "c2sc", "onum", "lnum", "tnum", "pnum", "frac", "ordn", "sups", "subs"].map(str::to_owned));
    let offered_master: Vec<String> = master.into_iter().filter(|tag| offered.contains(tag)).collect();
    let entries = designcraft_fonts::alternate_glyphs(&face, &offered_master);
    let stylistic: Vec<String> = (1..=20)
        .filter_map(|n| {
            let tag = format!("ss{n:02}");
            offered.contains(&tag).then_some(tag)
        })
        .collect();
    let mut alternates = ["salt", "aalt", "swsh", "titl", "calt", "hist", "jalt"].map(str::to_owned).to_vec();
    alternates.extend(stylistic.iter().cloned());
    let tag = |tag: &str| vec![tag.to_owned()];
    let specs: [(&str, &'static str, Vec<String>); 16] = [
        ("alternates", "Alternates", alternates),
        ("stylisticAlternates", "Stylistic Alternates", tag("salt")),
        ("accessAllAlternates", "Access All Alternates", tag("aalt")),
        ("swashes", "Swashes", tag("swsh")),
        ("titlingAlternates", "Titling Alternates", tag("titl")),
        ("contextualAlternates", "Contextual Alternates", tag("calt")),
        ("stylisticSets", "Stylistic Sets", stylistic),
        ("smallCapitals", "Small Capitals", vec!["smcp".to_owned(), "c2sc".to_owned()]),
        ("oldstyleFigures", "Oldstyle Figures", tag("onum")),
        ("liningFigures", "Lining Figures", tag("lnum")),
        ("tabularFigures", "Tabular Figures", tag("tnum")),
        ("proportionalFigures", "Proportional Figures", tag("pnum")),
        ("fractions", "Fractions", tag("frac")),
        ("ordinals", "Ordinals", tag("ordn")),
        ("superscript", "Superscript", tag("sups")),
        ("subscript", "Subscript", tag("subs")),
    ];
    for (id, label, tags) in specs {
        let cells = category_cells(&entries, &tags);
        if cells.is_empty() {
            continue;
        }
        categories.push(GlyphCategory { id: id.to_owned(), label, cells });
    }
    categories
}

/// What a grid shows: the cells, their columns, and the one texture they are drawn into.
struct GridModel {
    cells: Vec<GlyphCell>,
    cols: u32,
    tex: egui::TextureHandle,
}

/// The cells of font `family` `style` in category `filter` matching `query`, in as many columns as fit `ui`, and
/// their texture.
fn grid_model(
    ui: &mut egui::Ui,
    db: &designcraft_fonts::ScopedFonts<'_>,
    scope: u32,
    family: &str,
    style: &str,
    query: &str,
    filter: &str,
) -> GridModel {
    let t = Tokens::get(ui.ctx());
    let categories = glyph_categories(ui.ctx(), db, scope, family, style);
    let category = categories.iter().find(|category| category.id == filter).unwrap_or(&categories[0]);
    let q = query.trim();
    let code = q.strip_prefix("U+").or_else(|| q.strip_prefix("u+")).and_then(|h| u32::from_str_radix(h, 16).ok());
    // The scroll bar floats over the grid's right edge: leave it room.
    let scroll = &ui.spacing().scroll;
    let bar = scroll.bar_inner_margin + scroll.bar_width + scroll.bar_outer_margin;
    let cols = (((ui.available_width() - bar) / CELL).floor() as u32).max(1);
    let ppp = ui.ctx().pixels_per_point();
    let cell_px = (CELL * ppp).round().max(1.0) as u32;
    // The grid is one texture: no more rows than the GPU's largest texture holds (a narrow
    // panel of a large CJK font ran past it).
    let max_rows = (ui.ctx().input(|i| i.max_texture_side) as u32 / cell_px).max(1);
    let limit = MAX.min((max_rows * cols) as usize);
    let cells: Vec<GlyphCell> = category
        .cells
        .iter()
        .filter(|cell| {
            q.is_empty() || Some(cell.ch as u32) == code || q.contains(cell.ch) || format!("{:04X}", cell.ch as u32).contains(&q.to_ascii_uppercase())
        })
        .take(limit)
        .cloned()
        .collect();
    let gids: Vec<u32> = cells.iter().map(|cell| cell.gid).collect();
    let ink = t.text_strong;
    let key = egui::Id::unique((
        "glyph_grid",
        family,
        style,
        scope,
        category.id.as_str(),
        q,
        cols,
        cell_px,
        ink.to_array(),
        crate::font_watch::reloaded_epoch(),
    ));
    let tex: egui::TextureHandle = match ui.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        Some(t) => t,
        None => {
            let img = designcraft_render::glyphs::glyph_id_grid(db, family, style, &gids, cols, cell_px, ink.to_array());
            let ci = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
            let h = crate::widgets::load_texture(ui.ctx(), "glyph_grid", ci, egui::TextureOptions::LINEAR);
            ui.data_mut(|d| d.insert_temp(key, h.clone()));
            h
        }
    };
    GridModel { cells, cols, tex }
}

/// The face a glyph grid shows and the glyphs it keeps: the family and style, the query the search holds, and the
/// category filter.
#[derive(Clone, Copy)]
pub struct FaceQuery<'a> {
    family: &'a str,
    style: &'a str,
    query: &'a str,
    filter: &'a str,
}

impl<'a> FaceQuery<'a> {
    /// The characters of `family` `style` that match `query` (all of them when it is empty), in Entire Font.
    pub(crate) fn new(family: &'a str, style: &'a str, query: &'a str) -> Self {
        FaceQuery { family, style, query, filter: "entire" }
    }

    /// The same face with the category `filter` (falling back to Entire Font when the face has no such category).
    pub(crate) fn with_filter(mut self, filter: &'a str) -> Self {
        self.filter = filter;
        self
    }
}

/// What a framework glyph grid reports in a pass.
pub(crate) struct GridPass {
    /// The glyph picked by double-click, Enter or Space, or an Access activation.
    pub(crate) picked: Option<GlyphPick>,
    /// The glyph selected by a single click, double-click, Enter, Space or an Access activation.
    pub(crate) selected: Option<GlyphPick>,
    /// The character whose context menu was asked for: a secondary click on its cell, or Shift+F10 or the Menu key
    /// while its cell has the focus.
    pub(crate) context: Option<char>,
    /// Whether a context menu was asked for in this pass, over a cell or not.
    pub(crate) context_requested: bool,
    /// How many characters the grid shows.
    pub(crate) count: usize,
    /// The grid's response, which a context menu opens from.
    pub(crate) response: Option<egui::Response>,
}

/// How a framework glyph grid behaves besides drawing its cells.
#[derive(Clone, Copy)]
pub(crate) struct GridOptions {
    /// How tall the grid grows before it scrolls.
    pub(crate) max_height: f32,
    /// The cells take context-menu requests.
    pub(crate) context_menu: bool,
    /// A single click picks as well as selects (Find/Change's glyph chooser); otherwise a double-click, Enter, Space or
    /// an Access activation picks.
    pub(crate) pick_on_click: bool,
}

/// The same grid as a framework component in a framework scroll area, for the panels that show the framework.
pub(crate) fn framework_grid(
    ui: &mut egui::Ui,
    language: &str,
    db: &designcraft_fonts::ScopedFonts<'_>,
    scope: u32,
    face: FaceQuery<'_>,
    options: GridOptions,
) -> GridPass {
    let GridOptions { max_height, context_menu, pick_on_click } = options;
    use craft_ui_widgets::contract::{Props as _, Scroll, Show as _, ShowContainer as _};
    use craft_ui_widgets::layout_components::Stack;

    let FaceQuery { family, style, query, filter } = face;
    let GridModel { cells, cols, tex } = grid_model(ui, db, scope, family, style, query, filter);
    let count = cells.len();
    let height = ((count as u32).div_ceil(cols) as f32 * CELL).min(max_height);
    let mut pass = GridPass { picked: None, selected: None, context: None, context_requested: false, count, response: None };
    Stack::new().id_salt(("glyph_scroll", family, style)).fill_width().scroll(Scroll::vertical()).room_height(height).show(ui, |ui, _| {
        let mut grid = glyph_grid::GlyphGrid::new(crate::i18n::tr(language, "Glyphs").to_owned(), language, cells.clone(), cols, tex.clone());
        grid = grid.pick_on_click(pick_on_click);
        if context_menu {
            grid = grid.with_context_menu();
        }
        let out = grid.id_salt("glyph_grid").show(ui);
        if let Some(c) = out.hovered {
            out.response.clone().on_hover_text(glyph_label(language, c));
        }
        if pass.picked.is_none() {
            pass.picked = out.picked;
        }
        if pass.selected.is_none() {
            pass.selected = out.selected;
        }
        pass.context = pass.context.or(out.context);
        pass.context_requested |= out.context_requested;
        pass.response = Some(out.response);
    });
    pass
}

/// The glyph grid as a framework component: the cells of a face in one texture with cell borders and a hovered
/// cell outlined. The cells are one Tab stop; the arrows, Home and End move the focus over them. A click selects a
/// cell; a double-click, Enter or Space picks its glyph. A grid with a context menu also reports the cell it was
/// asked for.
pub(crate) mod glyph_grid {
    use super::{CELL, GlyphCell, GlyphPick};
    use craft_behavior::{Metrics, NavShape, PartRef, PressPhase, Roving, Sense};
    use craft_ui_widgets::contract::{Access, Common, Component, Cx, Input, MeasureCx, Name, NoValue, Outcome, PaintUi, PartsCx, Props as _, Role};
    use craft_ui_widgets::runtime::access::GridPlace;
    use craft_ui_widgets::runtime::env::Label;
    use craft_ui_widgets::runtime::focus::{ActivateKeys, KeyUse};
    use craft_ui_widgets::style::{ComponentStyle, FocusLook, StyleCx};
    use egui::{Rect, Vec2, pos2, vec2};

    const GLYPH: craft_behavior::PartKey = craft_behavior::PartKey::new("glyph");

    /// The part of the cell at `at`.
    fn cell(at: usize) -> PartRef {
        GLYPH.at(at as u64)
    }

    /// The look of the grid: no surface of its own, the painting is the grid's, and the focus ring of the focused cell.
    #[derive(Clone, Debug, PartialEq)]
    pub(crate) struct GlyphGridStyle {
        focus: FocusLook,
    }

    impl ComponentStyle for GlyphGridStyle {
        fn focus(&self) -> Option<&FocusLook> {
            Some(&self.focus)
        }

        fn metrics(&self) -> Metrics {
            Metrics::new()
        }
    }

    /// What the grid reports: its response, the glyph selected and picked in this pass, and the character whose
    /// context menu was asked for.
    #[derive(Debug)]
    pub(crate) struct GlyphGridOutput {
        pub(crate) response: egui::Response,
        pub(crate) picked: Option<GlyphPick>,
        pub(crate) selected: Option<GlyphPick>,
        pub(crate) context: Option<char>,
        /// Whether a context menu was asked for in this pass, over a cell or not.
        pub(crate) context_requested: bool,
        /// The character under the pointer.
        pub(crate) hovered: Option<char>,
    }

    impl Outcome for GlyphGridOutput {
        type Value = NoValue;

        fn response(&self) -> &egui::Response {
            &self.response
        }
    }

    /// The cells of a face in a grid of `cols` columns, drawn from `texture`.
    #[derive(craft_ui_widgets::contract::Component, craft_ui_widgets::contract::Props)]
    #[component(content_painter)]
    pub(crate) struct GlyphGrid {
        #[common]
        common: Common,
        /// The interface language the cells are named in.
        language: String,
        cells: Vec<GlyphCell>,
        cols: u32,
        texture: egui::TextureHandle,
        context_menu: bool,
        pick_on_click: bool,
        selected: Option<GlyphPick>,
        picked: Option<GlyphPick>,
        context: Option<char>,
    }

    impl GlyphGrid {
        /// A grid named `label` over `cells` in `cols` columns, its cells named in `language`.
        pub(crate) fn new(label: impl Into<Label>, language: &str, cells: Vec<GlyphCell>, cols: u32, texture: egui::TextureHandle) -> Self {
            GlyphGrid {
                common: Common::new(),
                language: language.to_owned(),
                cells,
                cols: cols.max(1),
                texture,
                context_menu: false,
                pick_on_click: false,
                selected: None,
                picked: None,
                context: None,
            }
            .label(label)
        }

        /// The cells take context-menu requests: a secondary click, Shift+F10 or the Menu key.
        pub(crate) fn with_context_menu(mut self) -> Self {
            self.context_menu = true;
            self
        }

        /// Whether a single click picks a cell's glyph as well as selecting it; off, a double-click, Enter, Space or an
        /// Access activation picks it.
        pub(crate) fn pick_on_click(mut self, on: bool) -> Self {
            self.pick_on_click = on;
            self
        }

        fn rows(&self) -> u32 {
            (self.cells.len() as u32).div_ceil(self.cols)
        }

        /// The rect of the cell at `at` in a grid at `rect`.
        fn cell_rect(&self, rect: Rect, at: usize) -> Rect {
            let cols = self.cols as usize;
            Rect::from_min_size(rect.min + vec2((at % cols) as f32 * CELL, (at / cols) as f32 * CELL), vec2(CELL, CELL))
        }

        /// The index of the cell at the point `p` of a grid at `rect`.
        fn cell_at(&self, rect: Rect, p: egui::Pos2) -> Option<usize> {
            if !rect.contains(p) {
                return None;
            }
            let (cx, cy) = (((p.x - rect.min.x) / CELL) as u32, ((p.y - rect.min.y) / CELL) as u32);
            if cx >= self.cols {
                return None;
            }
            let at = (cy * self.cols + cx) as usize;
            (at < self.cells.len()).then_some(at)
        }
    }

    impl Component for GlyphGrid {
        const ROLE: Role = Role::GRID;
        const OVERLAYS: bool = false;
        const KEYS: KeyUse = KeyUse::of(Input::Pointer).with_activate(ActivateKeys::Both);
        type Style = GlyphGridStyle;
        type Output = GlyphGridOutput;

        fn style(cx: &StyleCx<'_>, _: GlyphGridStyleKey) -> GlyphGridStyle {
            GlyphGridStyle { focus: cx.focus_look() }
        }

        fn measure(&mut self, _: &MeasureCx<'_, Self>) -> Vec2 {
            vec2(self.cols as f32 * CELL, self.rows() as f32 * CELL)
        }

        fn sense(&self) -> Sense {
            Sense::HOVER
        }

        fn parts(&mut self, rect: Rect, cx: &mut PartsCx<'_, Self>) {
            for at in 0..self.cells.len() {
                cx.part(cell(at), self.cell_rect(rect, at)).sense(Sense::CLICK | Sense::FOCUS).focusable();
            }
            cx.roving(Roving::new(NavShape::wrapped_grid(self.cols as usize)));
        }

        /// A click on a cell selects its glyph; with `pick_on_click` a click also picks it (only the first click of a
        /// double-click picks). A double-click, Enter, Space or an Access activation picks it too; a context request on
        /// a cell names its character.
        fn update(&mut self, cx: &mut Cx<'_, Self>) {
            use craft_ui_widgets::contract::Pointer as _;
            use craft_ui_widgets::runtime::commands::FireSource;
            for at in 0..self.cells.len() {
                let part = cell(at);
                let press = cx.part(part).press;
                let double = press.double_pressed();
                let activation = cx.part_activated(part);
                let clicks = match press.phase {
                    PressPhase::Release { start, .. } => start.clicks,
                    _ => 0,
                };
                let pick = if self.pick_on_click {
                    match activation {
                        Some(FireSource::Key | FireSource::Access) => true,
                        Some(FireSource::Pointer) => !double && clicks <= 1,
                        _ => false,
                    }
                } else {
                    double || matches!(activation, Some(FireSource::Key | FireSource::Access))
                };
                if pick {
                    let pick = GlyphPick { ch: self.cells[at].ch, feature: self.cells[at].feature.clone() };
                    self.picked = Some(pick.clone());
                    self.selected = Some(pick);
                } else if matches!(activation, Some(FireSource::Pointer)) {
                    self.selected = Some(GlyphPick { ch: self.cells[at].ch, feature: self.cells[at].feature.clone() });
                }
                if self.context_menu && cx.part_context_menu(part).is_some() {
                    self.context = Some(self.cells[at].ch);
                }
            }
        }

        /// A grid of named cells, each with its row and column.
        fn access(&self, access: &mut Access, _: &Cx<'_, Self>) {
            let cols = self.cols as usize;
            access.grid(GridPlace::grid(self.rows() as usize, cols));
            for (at, item) in self.cells.iter().enumerate() {
                let node = access.node(cell(at), Role::GRID_CELL);
                let pick = GlyphPick { ch: item.ch, feature: item.feature.clone() };
                node.name = Name::Text(super::glyph_pick_label(&self.language, &pick));
                node.grid = GridPlace::cell(at / cols, at % cols);
            }
        }

        fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
            let t = crate::theme::Tokens::get(&cx.ctx);
            let content = ui.content_painter(cx);
            let p = &content.painter;
            let r = cx.rect;
            p.rect_filled(r, 0.0, t.input);
            p.image(self.texture.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
            let stroke = egui::Stroke::new(1.0, t.border);
            for c in 1..self.cols {
                let x = r.min.x + c as f32 * CELL;
                p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], stroke);
            }
            for row in 1..self.rows() {
                let y = r.min.y + row as f32 * CELL;
                p.line_segment([pos2(r.min.x, y), pos2(r.max.x, y)], stroke);
            }
            if let Some(pos) = cx.ctx.input(|i| i.pointer.hover_pos())
                && let Some(at) = self.cell_at(r, pos)
            {
                let cell = self.cell_rect(r, at);
                p.rect_stroke(cell, 0.0, egui::Stroke::new(1.5, t.accent), egui::StrokeKind::Inside);
            }
        }

        fn finish(mut self, cx: Cx<'_, Self>) -> GlyphGridOutput {
            let hovered = cx.ctx.input(|i| i.pointer.hover_pos()).and_then(|p| self.cell_at(cx.rect, p)).map(|at| self.cells[at].ch);
            // A secondary click that reaches the grid rather than a cell asks for the hovered cell's menu.
            let context_requested = self.context_menu && (self.context.is_some() || cx.context_requested());
            if context_requested && self.context.is_none() {
                self.context = hovered;
            }
            GlyphGridOutput {
                response: cx.response.clone(),
                picked: self.picked,
                selected: self.selected,
                context: self.context,
                context_requested,
                hovered,
            }
        }
    }
}

/// Whether `id` is the glyph grid's texture. Icons and other images are textured meshes too.
#[cfg(test)]
fn is_glyph_grid(ctx: &egui::Context, id: egui::TextureId) -> bool {
    ctx.tex_manager().read().meta(id).is_some_and(|m| m.name == "glyph_grid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_leaves_room_for_the_scroll_bar() {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let ctx = crate::test_window::context();
        crate::theme::install_fonts(&ctx, "");
        crate::theme::apply(&ctx, &Tokens::for_brightness(crate::theme::Brightness::MediumDark));
        let scroll = ctx.global_style().spacing.scroll;
        let bar = scroll.bar_inner_margin + scroll.bar_width + scroll.bar_outer_margin;
        for width in [236.0, 256.0, 300.0, 333.0] {
            let mut panel = egui::Rect::NOTHING;
            let mut grid = None;
            for _ in 0..2 {
                // The app raises the texture limit for the grid (see `test_window`).
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 700.0))),
                    max_texture_side: Some(8192),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| {
                    ui.allocate_ui(vec2(width, 650.0), |ui| {
                        ui.set_width(width);
                        panel = ui.max_rect();
                        show(&mut app, ui);
                    });
                });
                out.textures_delta.clear();
                grid = out.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Mesh(m) if super::is_glyph_grid(&ctx, m.texture_id) => Some(m.calc_bounds()),
                    _ => None,
                });
            }
            let grid = grid.expect("the glyph grid is drawn");
            assert!(grid.right() <= panel.right() - bar + 0.5, "{width}: the grid {grid:?} runs under the scroll bar of {panel:?}");
            assert!(grid.right() > panel.right() - bar - CELL, "{width}: no column is left out ({grid:?})");
        }
    }

    fn entry(ch: char, gid: u32, feature: &str) -> designcraft_fonts::AlternateGlyph {
        designcraft_fonts::AlternateGlyph { ch, gid, feature: feature.to_owned() }
    }

    fn tags(names: &[&str]) -> Vec<String> {
        names.iter().map(|tag| (*tag).to_owned()).collect()
    }

    fn cached(id: &str) -> std::sync::Arc<Vec<GlyphCategory>> {
        std::sync::Arc::new(vec![GlyphCategory { id: id.to_owned(), label: "Category", cells: Vec::new() }])
    }

    #[test]
    fn category_cells_keeps_multiple_alternates_filtered_to_the_category_tags() {
        let entries = [entry('a', 10, "salt"), entry('a', 11, "aalt"), entry('a', 12, "swsh"), entry('b', 20, "salt")];
        let both = category_cells(&entries, &tags(&["salt", "aalt"]));
        assert_eq!(
            both,
            vec![
                GlyphCell { ch: 'a', gid: 10, feature: Some("salt".to_owned()) },
                GlyphCell { ch: 'a', gid: 11, feature: Some("aalt".to_owned()) },
                GlyphCell { ch: 'b', gid: 20, feature: Some("salt".to_owned()) },
            ],
            "both tags keep their alternate for 'a' in tag order; swsh is filtered out"
        );
        let salt = category_cells(&entries, &tags(&["salt"]));
        assert_eq!(
            salt,
            vec![GlyphCell { ch: 'a', gid: 10, feature: Some("salt".to_owned()) }, GlyphCell { ch: 'b', gid: 20, feature: Some("salt".to_owned()) },],
            "a single-tag category keeps only its tag"
        );
        let aalt = category_cells(&entries, &tags(&["aalt"]));
        assert_eq!(aalt, vec![GlyphCell { ch: 'a', gid: 11, feature: Some("aalt".to_owned()) }], "aalt keeps its own alternate");
    }

    #[test]
    fn category_cells_dedups_glyphs_keeping_the_first_tag_in_category_order() {
        let entries = [entry('a', 10, "aalt"), entry('a', 10, "salt")];
        assert_eq!(
            category_cells(&entries, &tags(&["salt", "aalt"])),
            vec![GlyphCell { ch: 'a', gid: 10, feature: Some("salt".to_owned()) }],
            "the same glyph from two tags keeps the first tag in category order"
        );
    }

    #[test]
    fn category_cells_keeps_a_shared_glyph_in_each_category_that_names_its_tag() {
        let entries = [entry('a', 10, "salt"), entry('a', 10, "aalt")];
        assert_eq!(
            category_cells(&entries, &tags(&["salt"])),
            vec![GlyphCell { ch: 'a', gid: 10, feature: Some("salt".to_owned()) }],
            "Stylistic Alternates keeps the glyph even when Access All Alternates shares it"
        );
        assert_eq!(
            category_cells(&entries, &tags(&["aalt"])),
            vec![GlyphCell { ch: 'a', gid: 10, feature: Some("aalt".to_owned()) }],
            "Access All Alternates keeps its own cell for the same glyph"
        );
    }

    #[test]
    fn glyph_category_cache_is_a_four_face_lru_keyed_by_epoch() {
        let mut cache = GlyphCategoryCache::default();
        let key = |family: u32, epoch: u64| (format!("family{family}"), "Regular".to_owned(), 7, epoch);
        for family in 0..5 {
            cache.insert(key(family, 1), cached(&format!("face{family}")));
        }
        assert_eq!(cache.entries.len(), 4, "the cache keeps at most four faces");
        assert!(cache.entries.iter().all(|((family, _, _, _), _)| family != "family0"), "the oldest face is evicted");
        assert_eq!(cache.entries[0].0.0, "family4", "the newest face is at the front");
        let hit = cache.get(&key(2, 1)).expect("a cached face is a hit");
        assert_eq!(hit[0].id, "face2");
        assert_eq!(cache.entries[0].0.0, "family2", "a hit moves the face to the front");
        assert!(cache.get(&key(2, 2)).is_none(), "a different epoch is a miss");
        assert!(cache.get(&key(0, 1)).is_none(), "an evicted face is a miss");
        let old = cache.entries.iter().find(|(entry, _)| entry == &key(3, 1)).expect("family3 is cached").1.clone();
        let replacement = cached("face3-replaced");
        cache.insert(key(3, 1), replacement.clone());
        assert_eq!(cache.entries.len(), 4, "replacing an existing key keeps the cache size");
        assert_eq!(cache.entries[0].0, key(3, 1), "the replaced key moves to the front");
        assert!(std::sync::Arc::ptr_eq(&cache.entries[0].1, &replacement), "the new categories replace the Arc");
        assert!(!std::sync::Arc::ptr_eq(&old, &replacement), "the old categories are no longer cached");
        assert!(cache.entries.iter().any(|(entry, _)| entry == &key(2, 1)), "other faces stay cached");
    }
}

#[cfg(test)]
mod framework_actions_tests {
    use super::*;
    use craft_ui_widgets::runtime::inspect::{Element, Recorded};
    use egui::{Event, Key, Modifiers, PointerButton, Rect};
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };
    use serde_json::Value;
    use std::sync::Arc;

    struct Rig {
        app: DesignApp,
        recorded: Option<Arc<Recorded>>,
        parent: Rect,
    }

    fn text_app() -> (DesignApp, Value, Value) {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({"pages": 1, "facingPages": false})).unwrap();
        let first = app.run("frame.create", json!({"rect": [72,72,372,300], "content": "text", "text": "first row\nsecond row"})).unwrap();
        let other = app.run("frame.create", json!({"rect": [390,72,590,300], "content": "text", "text": "other story"})).unwrap();
        app.run("text.select", json!({"story": first["story"], "anchor": 0, "focus": 0})).unwrap();
        app.run("type.char", json!({"attrs": {"fontFamily": designcraft_fonts::DEFAULT_FAMILY, "fontStyle": "Regular"}})).unwrap();
        let db = designcraft_fonts::FontDb::global();
        let face = db.face(designcraft_fonts::DEFAULT_FAMILY, "Regular");
        assert_eq!(face.family, designcraft_fonts::DEFAULT_FAMILY);
        assert!(!face.is_placeholder());
        for c in ['A', 'B', 'é', '\'', '"', ' '] {
            assert!(face.covers(c), "real fixture requires U+{:04X}", u32::from(c));
        }
        (app, first["story"].clone(), other["story"].clone())
    }

    fn install_arabic_fixture(ctx: &egui::Context, language: &str) {
        #[cfg(target_os = "macos")]
        let family = "Geeza Pro";
        #[cfg(target_os = "windows")]
        let family = "Segoe UI";
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let family = "DejaVu Sans";
        let db = designcraft_fonts::FontDb::global();
        assert!(db.has_family(family), "requires already-installed {family}, no install/tofu/locale skip");
        let face = db.face(family, "Regular");
        assert!(face.family.eq_ignore_ascii_case(family) && !face.is_placeholder());
        let keys = [
            "Glyphs",
            "Font Family",
            "Font Style",
            "Recently Used",
            "Insert",
            "Search: character or U+code",
            "{count} glyphs — double-click to insert at the text cursor",
        ];
        let mut covered = std::collections::BTreeSet::new();
        for key in keys {
            for c in crate::i18n::tr(language, key).chars().filter(|c| designcraft_fonts::is_rtl(*c) || ('\u{0600}'..='\u{06ff}').contains(c)) {
                assert!(face.covers(c), "{family} lacks Glyphs U+{:04X} from {key}", u32::from(c));
                covered.insert(c);
            }
        }
        assert!(!covered.is_empty());
        let mut definitions = ctx.fonts(|fonts| fonts.definitions().clone());
        let fallback = crate::theme::SystemFont::new("Arab", face.family.clone(), face.data().to_vec(), face.index());
        crate::theme::add_system_fallbacks(&mut definitions, &[fallback], language);
        ctx.set_fonts(definitions);
        eprintln!(
            "Glyphs Arabic fixture: {} {}, face {}, {} bytes, {} actual translated glyphs",
            face.family,
            face.style,
            face.index(),
            face.data().len(),
            covered.len()
        );
    }

    fn harness(mut app: DesignApp) -> Harness<'static, Rig> {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, "");
        app.install_framework(&ctx);
        app.raw_input_hook(&ctx, &mut egui::RawInput::default());
        let mut locale_fonts_ready = false;
        let mut h = Harness::builder().with_context(ctx).with_size(vec2(900.0, 600.0)).with_step_dt(1.0 / 60.0).build_ui_state(
            move |ui, rig: &mut Rig| {
                if !locale_fonts_ready {
                    locale_fonts_ready = true;
                    if rig.app.ui.language == "ar" {
                        install_arabic_fixture(ui.ctx(), &rig.app.ui.language);
                        return;
                    }
                }
                let region = ui.scope_id();
                let (_, recorded) = craft_ui_widgets::runtime::inspect::record(ui, region, |ui| show(&mut rig.app, ui));
                rig.parent = ui.min_rect();
                if recorded.is_some() {
                    rig.recorded = recorded;
                }
            },
            Rig { app, recorded: None, parent: Rect::NOTHING },
        );
        h.input_mut().max_texture_side = Some(8192);
        steps(&mut h, 3);
        h
    }

    fn steps(h: &mut Harness<'_, Rig>, count: usize) {
        for _ in 0..count {
            let mut raw = std::mem::take(h.input_mut());
            let ctx = h.ctx.clone();
            h.state_mut().app.raw_input_hook(&ctx, &mut raw);
            *h.input_mut() = raw;
            h.step();
        }
    }
    fn event(h: &mut Harness<'_, Rig>, event: Event) {
        h.input_mut().events.push(event);
        steps(h, 1);
    }
    fn key_mod(h: &mut Harness<'_, Rig>, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            event(h, Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
        steps(h, 2);
    }
    fn key(h: &mut Harness<'_, Rig>, key: Key) {
        key_mod(h, key, Modifiers::NONE);
    }
    fn pointer(h: &mut Harness<'_, Rig>, pos: egui::Pos2, pressed: bool) {
        event(h, Event::PointerMoved(pos));
        event(h, Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    fn click_at(h: &mut Harness<'_, Rig>, pos: egui::Pos2) {
        pointer(h, pos, true);
        pointer(h, pos, false);
        steps(h, 2);
    }
    fn label(h: &Harness<'_, Rig>, english: &str) -> String {
        crate::i18n::tr(&h.state().app.ui.language, english).to_owned()
    }
    fn panel_state(h: &Harness<'_, Rig>) -> super::State {
        // Observe the actual production state key, never install or alter a fixture state.
        h.ctx.data(|d| d.get_temp(egui::Id::unique("glyphs_panel"))).expect("production show persisted its state")
    }
    fn component(h: &Harness<'_, Rig>, kind: &str, name: &str) -> Element {
        let got: Vec<_> = h
            .state()
            .recorded
            .as_ref()
            .unwrap()
            .elements
            .iter()
            .filter(|e| e.component == kind && e.facts.as_ref().is_some_and(|f| f.name.as_deref() == Some(name)))
            .cloned()
            .collect();
        if got.len() != 1 {
            eprintln!("complete actual SDK record BEFORE accessibility traversal: {:#?}", h.state().recorded);
        }
        assert_eq!(
            got.len(),
            1,
            "one actual {kind} named {name}: {got:?}; complete actual SDK record: {:#?}; actual accessibility nodes (role, name, focus, optional AccessKit bounds in physical coordinates): {:?}",
            h.state().recorded,
            h.query_all_by(|_| true)
                .map(|node| (node.accesskit_node().role(), node.accesskit_node().label(), node.is_focused(), node.accesskit_node().bounding_box()))
                .collect::<Vec<_>>()
        );
        got[0].clone()
    }
    fn tab_to(h: &mut Harness<'_, Rig>, role: egui::accesskit::Role, name: Option<&str>) {
        let bound = h.query_all_by(|_| true).count();
        for _ in 0..=bound {
            if h.query_by(|n| n.role() == role && name.is_none_or(|name| n.label().as_deref() == Some(name))).is_some_and(|n| n.is_focused()) {
                return;
            }
            key(h, Key::Tab);
        }
        panic!("natural Tab could not reach actual {role:?} {name:?}");
    }
    fn query(h: &mut Harness<'_, Rig>, text: &str) {
        let name = label(h, "Search: character or U+code");
        tab_to(h, egui::accesskit::Role::TextInput, Some(&name));
        key_mod(h, Key::A, Modifiers::COMMAND);
        event(h, Event::Text(text.to_owned()));
        steps(h, 2);
        assert_eq!(panel_state(h).query, text, "query filters live before Enter/blur");
    }
    fn recent_pick(c: char) -> GlyphPick {
        GlyphPick { ch: c, feature: None }
    }
    fn recent_chars(h: &Harness<'_, Rig>) -> Vec<char> {
        panel_state(h).recent.iter().map(|pick| pick.ch).collect()
    }
    fn recent_label_of(h: &Harness<'_, Rig>, pick: &GlyphPick) -> String {
        recent_name(&h.state().app.ui.language, pick)
    }
    fn recent_label(h: &Harness<'_, Rig>, c: char) -> String {
        recent_label_of(h, &recent_pick(c))
    }
    fn recent_at_pick(h: &Harness<'_, Rig>, pick: &GlyphPick) -> egui::Pos2 {
        let name = recent_label_of(h, pick);
        let _ = component(h, "Button", &name);
        h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some(name.as_str())).rect().center()
    }
    fn recent_at(h: &Harness<'_, Rig>, c: char) -> egui::Pos2 {
        recent_at_pick(h, &recent_pick(c))
    }
    fn recent_click_pick(h: &mut Harness<'_, Rig>, pick: &GlyphPick) {
        let pos = recent_at_pick(h, pick);
        click_at(h, pos);
    }
    fn recent_click(h: &mut Harness<'_, Rig>, c: char) {
        recent_click_pick(h, &recent_pick(c));
    }
    fn recent_key(h: &mut Harness<'_, Rig>, c: char, activation: Key) {
        let name = recent_label(h, c);
        tab_to(h, egui::accesskit::Role::Button, Some(&name));
        key(h, activation);
    }
    fn grid_cells(h: &Harness<'_, Rig>, cols: usize) -> Vec<GlyphCell> {
        let st = panel_state(h);
        let fonts = super::super::fonts(&h.state().app);
        let scope = super::super::font_scope(&h.state().app);
        let categories = glyph_categories(&h.ctx, &fonts, scope, &st.family, &st.style);
        let category = categories.iter().find(|category| category.id == st.filter).unwrap_or(&categories[0]);
        let q = st.query.trim();
        let code = q.strip_prefix("U+").or_else(|| q.strip_prefix("u+")).and_then(|s| u32::from_str_radix(s, 16).ok());
        // The unchanged renderer's actual FontDb ordering, including its literal/hex union.
        let mut cells: Vec<_> = category
            .cells
            .iter()
            .filter(|cell| {
                q.is_empty()
                    || Some(u32::from(cell.ch)) == code
                    || q.contains(cell.ch)
                    || format!("{:04X}", u32::from(cell.ch)).contains(&q.to_ascii_uppercase())
            })
            .cloned()
            .collect();
        cells.truncate(MAX);
        let cell_px = (CELL * h.ctx.pixels_per_point()).round().max(1.0) as usize;
        let rows = (h.ctx.input(|i| i.max_texture_side) / cell_px).max(1);
        cells.truncate(rows * cols);
        cells
    }
    fn grid_chars(h: &Harness<'_, Rig>, cols: usize) -> Vec<char> {
        grid_cells(h, cols).into_iter().map(|cell| cell.ch).collect()
    }
    fn grid_mesh(h: &Harness<'_, Rig>) -> (Rect, Rect) {
        let found: Vec<_> = h
            .output()
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Mesh(mesh) if super::is_glyph_grid(&h.ctx, mesh.texture_id) => {
                    Some((mesh.calc_bounds(), shape.clip_rect.intersect(h.state().parent)))
                }
                _ => None,
            })
            .collect();
        assert_eq!(found.len(), 1, "actual parent must paint its one glyph atlas, not a test-created surface");
        found[0]
    }
    fn grid_cell_pos(h: &Harness<'_, Rig>, c: char) -> egui::Pos2 {
        let (rect, clip) = grid_mesh(h);
        let cols = (rect.width() / CELL).round() as usize;
        assert!(cols > 0);
        let chars = grid_chars(h, cols);
        assert_eq!((rect.height() / CELL).round() as usize, chars.len().div_ceil(cols));
        let at = chars.iter().position(|&value| value == c).expect("real selected face/query contains the requested glyph");
        let pos = rect.min + vec2((at % cols) as f32 * CELL + CELL * 0.5, (at / cols) as f32 * CELL + CELL * 0.5);
        assert!(clip.contains(pos), "stimulus must hit a visible cell of the real texture: {pos:?}, {rect:?}, {clip:?}");
        pos
    }
    fn grid_pick_current(h: &mut Harness<'_, Rig>, c: char) {
        let pos = grid_cell_pos(h, c);
        // The second press of two rapid clicks is the grid's double-click: it picks the glyph.
        click_at(h, pos);
        click_at(h, pos);
    }
    fn show_labels(h: &mut Harness<'_, Rig>) -> Vec<String> {
        let name = label(h, "Show");
        tab_to(h, egui::accesskit::Role::ComboBox, Some(&name));
        key(h, Key::Space);
        assert!(h.query_by(|n| n.role() == egui::accesskit::Role::ListBox).is_some(), "the Show chooser opens its list");
        let labels: Vec<String> =
            h.query_all_by(|n| n.role() == egui::accesskit::Role::ListBoxOption).filter_map(|n| n.accesskit_node().label()).collect();
        key(h, Key::Escape);
        assert!(h.query_by(|n| n.role() == egui::accesskit::Role::ListBox).is_none());
        labels
    }
    fn show_choose(h: &mut Harness<'_, Rig>, index: usize) {
        let name = label(h, "Show");
        tab_to(h, egui::accesskit::Role::ComboBox, Some(&name));
        key(h, Key::Space);
        assert!(h.query_by(|n| n.role() == egui::accesskit::Role::ListBox).is_some(), "the Show chooser opens its list");
        key(h, Key::Home);
        for _ in 0..index {
            key(h, Key::ArrowDown);
        }
        key(h, Key::Enter);
        assert!(h.query_by(|n| n.role() == egui::accesskit::Role::ListBox).is_none());
    }
    fn grid_pick(h: &mut Harness<'_, Rig>, c: char) {
        query(h, &format!("U+{:04X}", u32::from(c)));
        grid_pick_current(h, c);
    }
    fn count(h: &Harness<'_, Rig>, expected: usize) {
        let text = label(h, "{count} glyphs — double-click to insert at the text cursor").replace("{count}", &expected.to_string());
        assert!(
            h.query_by(|n| n.role() == egui::accesskit::Role::Label && n.value().as_deref() == Some(text.as_str())).is_some(),
            "expected complete count footer: {text}"
        );
    }
    fn calls(h: &Harness<'_, Rig>, start: usize) -> Vec<(String, Value)> {
        h.state().app.session.journal[start..].iter().filter(|(id, _)| id == "text.insert").cloned().collect()
    }
    fn raw(c: char) -> (String, Value) {
        ("text.insert".to_owned(), json!({"text":c.to_string(),"raw":true}))
    }
    fn undo_len(h: &Harness<'_, Rig>) -> usize {
        h.state().app.session.active().unwrap().history.undo.len()
    }
    fn story(h: &mut Harness<'_, Rig>, sid: &Value) -> String {
        h.state_mut().app.session.execute("story.get", &json!({"story":sid})).unwrap()["text"].as_str().unwrap().to_owned()
    }
    fn select(h: &mut Harness<'_, Rig>, sid: &Value, anchor: usize, focus: usize) {
        h.state_mut().app.run("text.select", json!({"story":sid,"anchor":anchor,"focus":focus})).unwrap();
        steps(h, 2);
    }
    fn undo(h: &mut Harness<'_, Rig>) {
        h.state_mut().app.run("edit.undo", json!({})).unwrap();
        steps(h, 2);
    }

    #[test]
    fn installed_default_and_cursor_font_style_pick_cancel_keep_document_and_natural_focus() {
        let (app, _, _) = text_app();
        let mut h = harness(app);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let history = undo_len(&h);
        let start = h.state().app.session.journal.len();
        assert_eq!(panel_state(&h).family, designcraft_fonts::DEFAULT_FAMILY);
        assert_eq!(panel_state(&h).style, "Regular");
        let name = label(&h, "Font Style");
        assert!(!component(&h, "Select", &name).facts.unwrap().disabled);
        assert!(
            h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.label().as_deref() == Some(name.as_str()))
                .accesskit_node()
                .has_popup()
                .is_some()
        );
        let styles = super::super::fonts(&h.state().app).styles(designcraft_fonts::DEFAULT_FAMILY);
        for desired in ["Bold", "Italic"] {
            let at = styles.iter().position(|s| s == desired).expect("real bundled family supplies the fixture style");
            tab_to(&mut h, egui::accesskit::Role::ComboBox, Some(&name));
            key(&mut h, Key::Space);
            assert!(h.query_by(|n| n.role() == egui::accesskit::Role::ListBox).is_some());
            key(&mut h, Key::Home);
            for _ in 0..at {
                key(&mut h, Key::ArrowDown);
            }
            key(&mut h, Key::Enter);
            assert_eq!(panel_state(&h).style, desired);
            assert!(h.query_by(|n| n.role() == egui::accesskit::Role::ListBox).is_none());
            assert!(
                h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.label().as_deref() == Some(name.as_str())).is_focused(),
                "ordinary style edits must not replace the focus identity"
            );
            key(&mut h, Key::Enter);
            key(&mut h, Key::Home);
            key(&mut h, Key::Escape);
            assert_eq!(panel_state(&h).style, desired, "cancel restores the actual picked style");
        }
        assert!(calls(&h, start).is_empty());
        assert_eq!(undo_len(&h), history);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
    }

    #[test]
    fn installed_real_family_pick_preserves_query_and_family_style_fallback_without_document_edits() {
        let (app, _, _) = text_app();
        let mut h = harness(app);
        query(&mut h, "é");
        let before = h.state().app.session.active().unwrap().doc.clone();
        let history = undo_len(&h);
        let start = h.state().app.session.journal.len();
        let family_name = label(&h, "Font Family");
        // The framework family field is a button that opens the Font menu popover; it reports itself as a combo box
        // named "Font Family" with the current family as its value.
        let pos = h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.label().as_deref() == Some(family_name.as_str())).rect().center();
        click_at(&mut h, pos);
        // The family menu naturally puts typing in its real search field.
        event(&mut h, Event::Text("Source Sans 3".to_owned()));
        steps(&mut h, 2);
        let pos = h.get_by(|n| n.role() == egui::accesskit::Role::Button && n.label().as_deref() == Some("Source Sans 3")).rect().center();
        click_at(&mut h, pos);
        let st = panel_state(&h);
        assert_eq!(st.family, "Source Sans 3");
        assert_eq!(st.style, super::super::fonts(&h.state().app).styles(&st.family).into_iter().next().unwrap_or_else(|| "Regular".into()));
        assert_eq!(st.query, "é");
        assert!(calls(&h, start).is_empty());
        assert_eq!(undo_len(&h), history);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
    }

    #[test]
    fn installed_missing_saved_family_has_real_empty_style_list_without_invented_edit_or_disabled_state() {
        let (mut app, _, _) = text_app();
        let family = "Glyphs Missing Saved Family";
        assert!(super::super::fonts(&app).styles(family).is_empty());
        app.run("type.char", json!({"attrs":{"fontFamily":family,"fontStyle":"Regular"}})).unwrap();
        let mut h = harness(app);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let history = undo_len(&h);
        let name = label(&h, "Font Style");
        assert_eq!(panel_state(&h).family, family);
        assert!(!component(&h, "Select", &name).facts.unwrap().disabled, "legacy empty chooser is not a document-edit refusal gate");
        tab_to(&mut h, egui::accesskit::Role::ComboBox, Some(&name));
        key(&mut h, Key::Space);
        key(&mut h, Key::ArrowDown);
        key(&mut h, Key::Enter);
        key(&mut h, Key::Escape);
        assert_eq!(panel_state(&h).style, "Regular");
        assert_eq!(undo_len(&h), history);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
    }

    #[test]
    fn installed_live_literal_unicode_code_and_no_match_queries_preserve_plain_escape_and_history() {
        let (app, sid, other) = text_app();
        let mut h = harness(app);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let first = story(&mut h, &sid);
        let second = story(&mut h, &other);
        let history = undo_len(&h);
        let start = h.state().app.session.journal.len();
        for q in ["é", " U+0041 ", "u+00E9", "0041", "'"] {
            query(&mut h, q);
            let (rect, _) = grid_mesh(&h);
            let chars = grid_chars(&h, (rect.width() / CELL).round() as usize);
            assert!(!chars.is_empty());
            count(&h, chars.len());
            if q.trim() == "U+0041" {
                assert!(
                    chars.contains(&'A') && chars.contains(&'U') && chars.contains(&'+'),
                    "preserve the existing code/literal union, not an exact-code-only rewrite"
                );
            }
            if q == "é" {
                assert_eq!(chars, ['é']);
            }
            if q == "'" {
                assert_eq!(chars, ['\'']);
            }
            let value = panel_state(&h).query;
            key(&mut h, Key::Escape);
            assert_eq!(panel_state(&h).query, value, "plain legacy Escape keeps typed query, never clears/restores it");
            let name = label(&h, "Search: character or U+code");
            assert!(
                !h.get_by(|n| n.role() == egui::accesskit::Role::TextInput && n.label().as_deref() == Some(name.as_str())).is_focused(),
                "plain Escape surrenders the actual field focus"
            );
        }
        let fonts = super::super::fonts(&h.state().app);
        let ui_face = fonts.face("Source Sans 3", "Regular");
        let grid_face = fonts.face(designcraft_fonts::DEFAULT_FAMILY, "Regular");
        assert_eq!(ui_face.family, "Source Sans 3");
        assert!(!ui_face.is_placeholder());
        let absent = ui_face
            .chars()
            .into_iter()
            .map(|(c, _)| c)
            .find(|c| !c.is_ascii() && !c.is_control() && !c.is_whitespace() && !grid_face.covers(*c))
            .expect("real bundled GUI face must supply a character the selected serif face lacks");
        assert!(ui_face.covers(absent) && !grid_face.covers(absent));
        query(&mut h, &absent.to_string());
        count(&h, 0);
        steps(&mut h, 3);
        assert!(calls(&h, start).is_empty());
        assert_eq!(story(&mut h, &sid), first);
        assert_eq!(story(&mut h, &other), second);
        assert_eq!(undo_len(&h), history);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
    }

    #[test]
    fn installed_query_is_unbounded_and_browsing_never_inserts_into_the_editor() {
        let (app, _, _) = text_app();
        let mut h = harness(app);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let history = undo_len(&h);
        let start = h.state().app.session.journal.len();
        let long = "A".repeat(1100);
        query(&mut h, &long);
        assert_eq!(panel_state(&h).query.chars().count(), 1100);
        count(&h, 1);
        assert_eq!(grid_chars(&h, 1), ['A']);
        key(&mut h, Key::Escape);
        assert_eq!(panel_state(&h).query, long);
        assert!(calls(&h, start).is_empty());
        assert_eq!(undo_len(&h), history);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
    }

    #[test]
    fn installed_real_atlas_hit_and_recent_pointer_keyboard_keep_exact_raw_replacement_and_undo() {
        let (app, sid, other) = text_app();
        let mut h = harness(app);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let history = undo_len(&h);
        let start = h.state().app.session.journal.len();
        grid_pick(&mut h, 'é');
        assert_eq!(calls(&h, start), [raw('é')]);
        assert_eq!(recent_chars(&h), ['é']);
        assert_eq!(story(&mut h, &sid), "éfirst row\nsecond row");
        assert_eq!(undo_len(&h), history + 1);
        undo(&mut h);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
        assert_eq!(recent_chars(&h), ['é'], "document Undo must not pretend to undo the panel MRU");
        for activation in [None, Some(Key::Space), Some(Key::Enter)] {
            select(&mut h, &sid, 0, 5);
            let before = h.state().app.session.active().unwrap().doc.clone();
            let history = undo_len(&h);
            let other_before = story(&mut h, &other);
            let start = h.state().app.session.journal.len();
            if let Some(key) = activation {
                recent_key(&mut h, 'é', key);
            } else {
                recent_click(&mut h, 'é');
            }
            assert_eq!(calls(&h, start), [raw('é')]);
            assert_eq!(story(&mut h, &sid), "é row\nsecond row");
            let text = h.state().app.session.active().unwrap().selection.text.unwrap();
            assert_eq!((text.anchor, text.focus), (2, 2));
            assert_eq!(story(&mut h, &other), other_before);
            assert_eq!(undo_len(&h), history + 1);
            steps(&mut h, 3);
            assert_eq!(calls(&h, start).len(), 1);
            undo(&mut h);
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
        }
    }

    #[test]
    fn installed_literal_quote_and_space_actions_bypass_smart_quotes_and_autocorrect() {
        for c in ['\'', '"', ' '] {
            let (mut app, sid, other) = text_app();
            app.run("prefs.set", json!({"typographersQuotes":true,"autocorrect":true,"autocorrectList":[["first","corrected"]]})).unwrap();
            if c == ' ' {
                app.run("text.select", json!({"story":sid,"anchor":5,"focus":5})).unwrap();
            }
            let mut h = harness(app);
            let before = h.state().app.session.active().unwrap().doc.clone();
            let history = undo_len(&h);
            let start = h.state().app.session.journal.len();
            grid_pick(&mut h, c);
            assert_eq!(calls(&h, start), [raw(c)]);
            let expected = if c == ' ' { "first  row\nsecond row".to_owned() } else { format!("{c}first row\nsecond row") };
            assert_eq!(story(&mut h, &sid), expected);
            assert_eq!(story(&mut h, &other), "other story");
            assert_eq!(undo_len(&h), history + 1);
            undo(&mut h);
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
            let start = h.state().app.session.journal.len();
            recent_click(&mut h, c);
            assert_eq!(calls(&h, start), [raw(c)]);
            assert_eq!(story(&mut h, &sid), expected);
        }
    }

    #[test]
    fn installed_success_only_recent_dedup_order_cap_and_real_refusal_preserve_history() {
        let (app, sid, _) = text_app();
        let mut h = harness(app);
        let start = h.state().app.session.journal.len();
        for c in 'A'..='M' {
            grid_pick(&mut h, c);
        }
        assert_eq!(calls(&h, start), ('A'..='M').map(raw).collect::<Vec<_>>());
        let expected: Vec<_> = ('B'..='M').rev().collect();
        assert_eq!(recent_chars(&h), expected);
        recent_key(&mut h, 'D', Key::Space);
        let mut reordered = expected.clone();
        reordered.retain(|&c| c != 'D');
        reordered.insert(0, 'D');
        assert_eq!(recent_chars(&h), reordered);
        assert_eq!(calls(&h, start).len(), 14);
        h.state_mut().app.run("selection.set", json!({"ids":[]})).unwrap();
        steps(&mut h, 2);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let history = undo_len(&h);
        let text = story(&mut h, &sid);
        let start = h.state().app.session.journal.len();
        recent_click(&mut h, 'B');
        assert!(calls(&h, start).is_empty(), "real refusal is not a successful journal insertion");
        assert!(h.state().app.ui.status.contains("insertion point"));
        assert_eq!(recent_chars(&h), reordered);
        assert_eq!(story(&mut h, &sid), text);
        assert_eq!(undo_len(&h), history);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
        select(&mut h, &sid, 0, 0);
        recent_click(&mut h, 'B');
        assert_eq!(calls(&h, start), [raw('B')]);
        assert_eq!(panel_state(&h).recent[0], recent_pick('B'));
    }

    #[test]
    fn installed_held_recent_cancels_other_story_range_cell_document_and_absence_with_fresh_recovery() {
        for transition in ["range", "story", "cell", "document", "absent"] {
            let (mut app, sid, other) = text_app();
            let table = if transition == "cell" { Some(app.run("table.insert", json!({"rows":1,"cols":2})).unwrap()["table"].clone()) } else { None };
            let mut h = harness(app);
            grid_pick(&mut h, 'A');
            assert_eq!(recent_chars(&h), ['A']);
            let pos = recent_at(&h, 'A');
            pointer(&mut h, pos, true);
            match transition {
                "range" => {
                    h.state_mut().app.run("text.select", json!({"story":sid,"anchor":2,"focus":5})).unwrap();
                }
                "story" => {
                    h.state_mut().app.run("text.select", json!({"story":other,"anchor":1,"focus":3})).unwrap();
                }
                "cell" => {
                    h.state_mut().app.run("table.select", json!({"story":sid,"table":table,"row":0,"col":1,"what":"cell"})).unwrap();
                    assert_eq!(h.state().app.session.active().unwrap().selection.text.unwrap().cell.unwrap().col, 1);
                }
                "document" => {
                    h.state_mut().app.run("file.new", json!({"pages":1})).unwrap();
                    let frame = h.state_mut().app.run("frame.create", json!({"rect":[72,72,372,300],"content":"text","text":"new story"})).unwrap();
                    h.state_mut().app.run("text.select", json!({"story":frame["story"],"anchor":0,"focus":0})).unwrap();
                }
                "absent" => {
                    h.state_mut().app.run("selection.set", json!({"ids":[]})).unwrap();
                }
                _ => panic!("unknown case {transition:?}"),
            }
            steps(&mut h, 2);
            let before = h.state().app.session.active().unwrap().doc.clone();
            let original = h.state().app.session.documents()[0].doc.clone();
            let history = undo_len(&h);
            let start = h.state().app.session.journal.len();
            let saved_query = panel_state(&h).query;
            pointer(&mut h, pos, false);
            steps(&mut h, 3);
            assert!(calls(&h, start).is_empty(), "held action cancelled across {transition}");
            assert_eq!(undo_len(&h), history);
            assert_eq!(recent_chars(&h), ['A']);
            assert_eq!(panel_state(&h).query, saved_query, "target fencing must not reset persistent browser state");
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
            assert!(Arc::ptr_eq(&h.state().app.session.documents()[0].doc, &original));
            if transition == "absent" {
                select(&mut h, &sid, 0, 0);
            }
            let text = h.state().app.session.active().unwrap().selection.text.unwrap();
            let mut expected = before.text_story(text.story, text.cell).unwrap().text.clone();
            expected.replace_range(text.range(), "A");
            recent_click(&mut h, 'A');
            assert_eq!(calls(&h, start), [raw('A')]);
            let active = h.state().app.session.active().unwrap();
            assert_eq!(active.doc.text_story(text.story, text.cell).unwrap().text, expected, "fresh real action reaches the exact new text target");
            assert_eq!(undo_len(&h), history + 1);
            undo(&mut h);
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
            assert!(Arc::ptr_eq(&h.state().app.session.documents()[0].doc, &original));
        }
    }

    #[test]
    fn installed_held_recent_slot_cannot_follow_real_keyboard_mru_reassignment() {
        let (app, sid, _) = text_app();
        let mut h = harness(app);
        grid_pick(&mut h, 'A');
        grid_pick(&mut h, 'B');
        assert_eq!(recent_chars(&h), ['B', 'A']);
        let old_name = recent_label(&h, 'B');
        let old_owner = component(&h, "Button", &old_name).id;
        let pos = recent_at(&h, 'B');
        pointer(&mut h, pos, true);
        let start = h.state().app.session.journal.len();
        // A real independent keyboard activation updates the real MRU while the pointer is held.
        // No fixture writes its recent vector or forges a second primary-pointer press.
        recent_key(&mut h, 'A', Key::Space);
        assert_eq!(calls(&h, start), [raw('A')], "establish the real reassignment stimulus before testing the held release");
        assert_eq!(recent_chars(&h), ['A', 'B']);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let text = story(&mut h, &sid);
        let history = undo_len(&h);
        assert_ne!(component(&h, "Button", &old_name).id, old_owner, "normal insertion changed the complete text target");
        pointer(&mut h, pos, false);
        steps(&mut h, 3);
        assert_eq!(calls(&h, start), [raw('A')], "release cannot activate the character now occupying the old recent slot");
        assert_eq!(story(&mut h, &sid), text);
        assert_eq!(undo_len(&h), history);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
        recent_click(&mut h, 'B');
        assert_eq!(calls(&h, start), [raw('A'), raw('B')]);
    }

    #[test]
    fn installed_complete_translated_names_and_rtl_keep_real_style_query_and_recent_keyboard_input() {
        for language in ["de", "ar"] {
            let (mut app, sid, _) = text_app();
            app.ui.language = language.to_owned();
            let mut h = harness(app);
            let name = label(&h, "Font Style");
            let style = component(&h, "Select", &name);
            assert_eq!(style.facts.as_ref().unwrap().name.as_deref(), Some(name.as_str()));
            assert!(style.stop.is_some());
            let before = h.state().app.session.active().unwrap().doc.clone();
            let history = undo_len(&h);
            let start = h.state().app.session.journal.len();
            tab_to(&mut h, egui::accesskit::Role::ComboBox, Some(&name));
            key(&mut h, Key::Enter);
            key(&mut h, Key::End);
            key(&mut h, Key::Escape);
            assert_eq!(panel_state(&h).style, "Regular");
            query(&mut h, "u+0041");
            assert_eq!(panel_state(&h).query, "u+0041", "RTL must retain logical code order");
            assert!(calls(&h, start).is_empty());
            assert_eq!(undo_len(&h), history);
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
            grid_pick_current(&mut h, 'A');
            assert_eq!(calls(&h, start), [raw('A')]);
            let insert = label(&h, "Insert");
            assert_ne!(insert, "Insert");
            let expected = format!("{insert}: A (U+0041)");
            assert_eq!(component(&h, "Button", &expected).facts.as_ref().unwrap().name.as_deref(), Some(expected.as_str()));
            assert!(!component(&h, "Button", &expected).facts.unwrap().disabled);
            recent_key(&mut h, 'A', Key::Space);
            assert_eq!(calls(&h, start), [raw('A'), raw('A')]);
            assert_eq!(story(&mut h, &sid), "AAfirst row\nsecond row");
        }
    }

    #[test]
    fn installed_default_without_text_and_real_nondefault_cursor_font_initialize_without_edits() {
        for text_cursor in [false, true] {
            let (mut app, _, _) = text_app();
            if text_cursor {
                app.run("type.char", json!({"attrs": {"fontFamily": "Source Sans 3", "fontStyle": "Italic"}})).unwrap();
            } else {
                app.run("selection.set", json!({"ids": []})).unwrap();
            }
            let before = app.session.active().unwrap().doc.clone();
            let history = app.session.active().unwrap().history.undo.len();
            let h = harness(app);
            let st = panel_state(&h);
            assert_eq!(st.family, if text_cursor { "Source Sans 3" } else { designcraft_fonts::DEFAULT_FAMILY });
            assert_eq!(st.style, if text_cursor { "Italic" } else { "Regular" });
            assert_eq!(undo_len(&h), history);
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
        }
    }
    // The public plain-field opt-in is an isolated caller trial, not native-parent or visual parity.
    fn sdk_query(h: &Harness<'_, Rig>, expected: &str, focused: bool) -> Element {
        let name = label(h, "Search: character or U+code");
        assert_eq!(panel_state(h).query, expected, "existing persisted query updates live before Enter/blur");
        let field = component(h, "TextField", &name);
        assert!(field.part.is_none(), "inspect the actual field root, never a different part");
        let facts = field.facts.as_ref().unwrap();
        assert_eq!(facts.role, format!("{:?}", egui::accesskit::Role::TextInput));
        assert!(!facts.disabled && facts.interactive);
        assert_eq!(facts.value.as_deref(), Some(expected), "complete SDK literal value");
        let node = h.get_by(|n| n.role() == egui::accesskit::Role::TextInput && n.label().as_deref() == Some(name.as_str()));
        assert_eq!(node.value().as_deref(), Some(expected), "complete actual AccessKit value");
        assert_eq!(node.is_focused(), focused, "actual named field focus at this input boundary");
        let bounds = node.rect();
        assert!(bounds.width() > 0.0 && bounds.height() > 0.0, "real named field bounds remain required");
        assert!(field.rect.contains(bounds.center()), "recorded field must contain its actual AX hit target");
        field
    }
    fn query_target(h: &Harness<'_, Rig>) -> String {
        let st = h.state().app.session.active().unwrap();
        format!("{:?}", (st.uid, st.identity_epoch, &st.selection.text, &st.selection.cells))
    }

    #[test]
    fn installed_plain_sdk_query_keeps_each_live_edit_and_actual_focus_until_escape_then_fresh_refocus() {
        let (mut app, sid, other) = text_app();
        app.run("text.select", json!({"story":sid,"anchor":2,"focus":7})).unwrap();
        let mut h = harness(app);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let target = query_target(&h);
        let history = undo_len(&h);
        let first = story(&mut h, &sid);
        let second = story(&mut h, &other);
        let start = h.state().app.session.journal.len();
        let unchanged = |h: &mut Harness<'_, Rig>| {
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
            assert_eq!(query_target(h), target, "typing a query must not move the actual document/range/cell target");
            assert_eq!(undo_len(h), history);
            assert!(calls(h, start).is_empty());
            assert_eq!(story(h, &sid), first);
            assert_eq!(story(h, &other), second);
        };
        let name = label(&h, "Search: character or U+code");
        let id = sdk_query(&h, "", false).id;
        tab_to(&mut h, egui::accesskit::Role::TextInput, Some(&name));
        assert_eq!(sdk_query(&h, "", true).id, id);
        event(&mut h, Event::Text("al".to_owned()));
        assert_eq!(sdk_query(&h, "al", true).id, id);
        unchanged(&mut h);
        key_mod(&mut h, Key::A, Modifiers::COMMAND);
        assert_eq!(sdk_query(&h, "al", true).id, id);
        unchanged(&mut h);
        key(&mut h, Key::Backspace);
        assert_eq!(sdk_query(&h, "", true).id, id);
        unchanged(&mut h);
        event(&mut h, Event::Text("zz".to_owned()));
        assert_eq!(sdk_query(&h, "zz", true).id, id);
        unchanged(&mut h);
        key(&mut h, Key::Escape);
        assert_eq!(sdk_query(&h, "zz", false).id, id);
        assert_eq!(panel_state(&h).query, "zz", "first Escape keeps the last live query, not the run start");
        unchanged(&mut h);
        tab_to(&mut h, egui::accesskit::Role::TextInput, Some(&name));
        assert_eq!(sdk_query(&h, "zz", true).id, id);
        key_mod(&mut h, Key::A, Modifiers::COMMAND);
        event(&mut h, Event::Text("é".to_owned()));
        assert_eq!(sdk_query(&h, "é", true).id, id);
        unchanged(&mut h);
        key(&mut h, Key::Escape);
        assert_eq!(sdk_query(&h, "é", false).id, id);
        assert_eq!(panel_state(&h).query, "é");
        unchanged(&mut h);
    }

    #[test]
    fn installed_plain_sdk_query_real_pointer_clean_escape_and_enter_preserve_document_and_other_story() {
        let (mut app, sid, other) = text_app();
        app.run("text.select", json!({"story":other,"anchor":1,"focus":4})).unwrap();
        let mut h = harness(app);
        let before = h.state().app.session.active().unwrap().doc.clone();
        let target = query_target(&h);
        let history = undo_len(&h);
        let first = story(&mut h, &sid);
        let second = story(&mut h, &other);
        let start = h.state().app.session.journal.len();
        let unchanged = |h: &mut Harness<'_, Rig>| {
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
            assert_eq!(query_target(h), target);
            assert_eq!(undo_len(h), history);
            assert!(calls(h, start).is_empty(), "query typing/Enter/Escape must not insert into the editor");
            assert_eq!(story(h, &sid), first);
            assert_eq!(story(h, &other), second);
        };
        let name = label(&h, "Search: character or U+code");
        let id = sdk_query(&h, "", false).id;
        let pos = h.get_by(|n| n.role() == egui::accesskit::Role::TextInput && n.label().as_deref() == Some(name.as_str())).rect().center();
        click_at(&mut h, pos);
        assert_eq!(sdk_query(&h, "", true).id, id);
        key(&mut h, Key::Escape);
        assert_eq!(sdk_query(&h, "", false).id, id);
        unchanged(&mut h);
        let pos = h.get_by(|n| n.role() == egui::accesskit::Role::TextInput && n.label().as_deref() == Some(name.as_str())).rect().center();
        click_at(&mut h, pos);
        assert_eq!(sdk_query(&h, "", true).id, id);
        event(&mut h, Event::Text("u+0041".to_owned()));
        assert_eq!(sdk_query(&h, "u+0041", true).id, id);
        unchanged(&mut h);
        key(&mut h, Key::Enter);
        assert_eq!(panel_state(&h).query, "u+0041", "Enter never inserts or rewrites the live query");
        unchanged(&mut h);
        key(&mut h, Key::Escape);
        assert_eq!(sdk_query(&h, "u+0041", false).id, id);
        unchanged(&mut h);
    }

    #[test]
    fn installed_plain_sdk_query_has_complete_translated_semantics_and_real_logical_unicode_code_input() {
        for language in ["", "de", "ar"] {
            let (mut app, _, _) = text_app();
            app.ui.language = language.to_owned();
            let mut h = harness(app);
            let before = h.state().app.session.active().unwrap().doc.clone();
            let target = query_target(&h);
            let history = undo_len(&h);
            let start = h.state().app.session.journal.len();
            let name = label(&h, "Search: character or U+code");
            let id = sdk_query(&h, "", false).id;
            tab_to(&mut h, egui::accesskit::Role::TextInput, Some(&name));
            event(&mut h, Event::Text("é".to_owned()));
            assert_eq!(sdk_query(&h, "é", true).id, id);
            key_mod(&mut h, Key::A, Modifiers::COMMAND);
            event(&mut h, Event::Text("u+0041".to_owned()));
            assert_eq!(sdk_query(&h, "u+0041", true).id, id);
            assert_eq!(panel_state(&h).query, "u+0041", "RTL preserves the actual logical query");
            key(&mut h, Key::Escape);
            assert_eq!(sdk_query(&h, "u+0041", false).id, id);
            assert_eq!(query_target(&h), target);
            assert_eq!(undo_len(&h), history);
            assert!(calls(&h, start).is_empty());
            assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
        }
    }

    #[test]
    fn installed_grid_click_selects_and_double_click_inserts_once() {
        let (app, sid, other) = text_app();
        let mut h = harness(app);
        query(&mut h, "U+0041");
        let before = h.state().app.session.active().unwrap().doc.clone();
        let history = undo_len(&h);
        let start = h.state().app.session.journal.len();
        let first = story(&mut h, &sid);
        let second = story(&mut h, &other);
        let pos = grid_cell_pos(&h, 'A');
        click_at(&mut h, pos);
        assert!(calls(&h, start).is_empty(), "a single click only selects a glyph");
        assert_eq!(story(&mut h, &sid), first);
        assert_eq!(story(&mut h, &other), second);
        assert_eq!(undo_len(&h), history);
        assert!(Arc::ptr_eq(&h.state().app.session.active().unwrap().doc, &before));
        let st = panel_state(&h);
        assert_eq!(st.selected, Some(GlyphPick { ch: 'A', feature: None }));
        let info = glyph_label(&h.state().app.ui.language, 'A');
        assert!(
            h.query_by(|n| n.role() == egui::accesskit::Role::Label && n.value().as_deref() == Some(info.as_str())).is_some(),
            "the selected glyph's name and code point show in the info line: {info}"
        );
        // Separate the click run past the multi-click window so the next two clicks are a double click, not a triple.
        steps(&mut h, 24);
        click_at(&mut h, pos);
        click_at(&mut h, pos);
        assert_eq!(calls(&h, start), [raw('A')], "a double-click inserts the glyph once");
        assert_eq!(story(&mut h, &sid), "Afirst row\nsecond row");
        assert_eq!(story(&mut h, &other), second);
        assert_eq!(undo_len(&h), history + 1);
    }

    #[test]
    fn installed_inter_regular_show_filters_alternates_and_inserts_with_feature() {
        let (mut app, sid, _) = text_app();
        app.run("type.char", json!({"attrs": {"fontFamily": "Inter", "fontStyle": "Regular"}})).unwrap();
        let mut h = harness(app);
        assert_eq!(panel_state(&h).family, "Inter");
        assert_eq!(panel_state(&h).style, "Regular");
        assert_eq!(panel_state(&h).filter, "entire");
        let (rect, _) = grid_mesh(&h);
        let cols = (rect.width() / CELL).round() as usize;
        let entire = grid_cells(&h, cols);
        assert!(!entire.is_empty());
        let fonts = super::super::fonts(&h.state().app);
        let scope = super::super::font_scope(&h.state().app);
        let categories = glyph_categories(&h.ctx, &fonts, scope, "Inter", "Regular");
        let ids: Vec<&str> = categories.iter().map(|c| c.id.as_str()).collect();
        assert!(ids.contains(&"entire") && ids.contains(&"alternates"), "Inter offers Entire Font and Alternates: {ids:?}");
        let alternates = categories.iter().position(|c| c.id == "alternates").expect("Inter offers alternates");
        let expected_labels: Vec<String> = categories.iter().map(|c| label(&h, c.label)).collect();
        let options = show_labels(&mut h);
        assert_eq!(options, expected_labels, "the Show chooser offers the face's categories");
        assert!(options.contains(&label(&h, "Entire Font")));
        assert!(options.contains(&label(&h, "Alternates")));
        assert!(options.len() > 2, "Inter offers more than Entire Font and Alternates: {options:?}");
        show_choose(&mut h, alternates);
        assert_eq!(panel_state(&h).filter, "alternates");
        let cells = grid_cells(&h, cols);
        assert!(!cells.is_empty());
        assert!(cells.len() < entire.len(), "the Alternates category is a subset of the font's characters: {} vs {}", cells.len(), entire.len());
        assert!(cells.iter().all(|cell| cell.feature.is_some()), "every Alternates cell names its feature: {cells:?}");
        let target = cells[0].clone();
        let tag = target.feature.clone().unwrap();
        let expected_name = glyph_pick_label(&h.state().app.ui.language, &GlyphPick { ch: target.ch, feature: Some(tag.clone()) });
        assert!(
            h.query_all_by(|n| n.role() == egui::accesskit::Role::GridCell && n.label().as_deref() == Some(expected_name.as_str())).next().is_some(),
            "the alternate cell's accessible name names its feature: {expected_name}"
        );
        let start = h.state().app.session.journal.len();
        let history = undo_len(&h);
        grid_pick_current(&mut h, target.ch);
        assert_eq!(
            calls(&h, start),
            [("text.insert".to_owned(), json!({"text": target.ch.to_string(), "raw": true, "features": [tag.clone()]}))],
            "the picked alternate inserts with its feature"
        );
        assert_eq!(undo_len(&h), history + 1);
        select(&mut h, &sid, 0, 1);
        let attrs = h.state_mut().app.run("type.selectionAttrs", json!({})).unwrap();
        let applied = attrs["chars"]["otfFeatures"].as_array().cloned().unwrap_or_default();
        assert!(applied.contains(&json!(tag)), "the inserted character's OpenType features contain {tag}: {attrs}");
        show_choose(&mut h, 0);
        assert_eq!(panel_state(&h).filter, "entire");
        assert_eq!(grid_chars(&h, cols), entire.iter().map(|cell| cell.ch).collect::<Vec<_>>());
    }

    #[test]
    fn installed_inter_regular_alternate_recent_reinserts_with_feature() {
        let (mut app, _, other) = text_app();
        app.run("type.char", json!({"attrs": {"fontFamily": "Inter", "fontStyle": "Regular"}})).unwrap();
        let mut h = harness(app);
        let fonts = super::super::fonts(&h.state().app);
        let scope = super::super::font_scope(&h.state().app);
        let categories = glyph_categories(&h.ctx, &fonts, scope, "Inter", "Regular");
        let alternates = categories.iter().position(|c| c.id == "alternates").expect("Inter offers alternates");
        show_choose(&mut h, alternates);
        assert_eq!(panel_state(&h).filter, "alternates");
        let (rect, _) = grid_mesh(&h);
        let cols = (rect.width() / CELL).round() as usize;
        let target = grid_cells(&h, cols).into_iter().next().expect("the Alternates category shows cells");
        let tag = target.feature.clone().expect("every Alternates cell names its feature");
        let pick = GlyphPick { ch: target.ch, feature: Some(tag.clone()) };
        let start = h.state().app.session.journal.len();
        grid_pick_current(&mut h, target.ch);
        let inserted = ("text.insert".to_owned(), json!({"text": target.ch.to_string(), "raw": true, "features": [tag.clone()]}));
        assert_eq!(calls(&h, start), std::slice::from_ref(&inserted), "the picked alternate inserts with its feature");
        assert_eq!(panel_state(&h).recent.first(), Some(&pick), "Recently Used keeps the alternate's feature");
        let label_text = recent_label_of(&h, &pick);
        assert!(label_text.contains(&tag), "the Recent button names the feature: {label_text}");
        select(&mut h, &other, 2, 2);
        let start = h.state().app.session.journal.len();
        recent_click_pick(&mut h, &pick);
        assert_eq!(calls(&h, start), [inserted], "the Recent button re-inserts the alternate with the same feature");
        assert_eq!(story(&mut h, &other), format!("ot{}her story", target.ch));
    }

    #[test]
    fn installed_font_without_alternates_offers_only_entire_font() {
        let family = "Glyphs No Alternates Fixture";
        let bytes = designcraft_fonts::testing::font_with(family, &['A', 'B', 'C']).expect("bundled Source Sans 3 builds a synthetic face");
        let bytes = designcraft_fonts::testing::without_table(&bytes, *b"GSUB").expect("font tables support removing GSUB");
        assert!(designcraft_fonts::FontDb::global().add_font(bytes) > 0, "the synthetic no-alternates face registers");
        let db = designcraft_fonts::FontDb::global();
        let face = db.face(family, "Regular");
        assert_eq!(face.family, family);
        let tags: Vec<String> = designcraft_fonts::font_features(&face).tags.into_iter().collect();
        assert!(designcraft_fonts::alternate_glyphs(&face, &tags).is_empty(), "the synthetic face has no single-character alternates: {tags:?}");
        let (mut app, _, _) = text_app();
        app.run("type.char", json!({"attrs": {"fontFamily": family, "fontStyle": "Regular"}})).unwrap();
        let mut h = harness(app);
        assert_eq!(panel_state(&h).family, family);
        assert_eq!(panel_state(&h).style, "Regular");
        let fonts = super::super::fonts(&h.state().app);
        let scope = super::super::font_scope(&h.state().app);
        let categories = glyph_categories(&h.ctx, &fonts, scope, family, "Regular");
        assert_eq!(categories.len(), 1, "only Entire Font is offered: {:?}", categories.iter().map(|c| c.id.as_str()).collect::<Vec<_>>());
        assert_eq!(categories[0].id, "entire");
        assert_eq!(show_labels(&mut h), [label(&h, "Entire Font")], "the Show chooser offers only Entire Font");
    }
}

#[cfg(test)]
mod pick_on_click_tests {
    use super::glyph_grid::GlyphGrid;
    use super::{CELL, GlyphCell, GlyphPick};
    use crate::DesignApp;
    use craft_ui_widgets::contract::{Props as _, Show as _};
    use egui::{Event, Modifiers, PointerButton, Rect, vec2};
    use egui_kittest::Harness;
    use serde_json::json;

    struct Rig {
        app: DesignApp,
        cells: Vec<GlyphCell>,
        texture: egui::TextureHandle,
        cols: u32,
        pick_on_click: bool,
        picks: Vec<GlyphPick>,
        selected: Option<GlyphPick>,
        grid_rect: Rect,
    }

    fn harness(pick_on_click: bool) -> Harness<'static, Rig> {
        let mut app = DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx, "");
        app.install_framework(&ctx);
        app.raw_input_hook(&ctx, &mut egui::RawInput::default());
        let texture = ctx.load_texture("glyph_grid", egui::ColorImage::filled([2, 2], egui::Color32::WHITE), egui::TextureOptions::LINEAR);
        let cells = vec![
            GlyphCell { ch: 'A', gid: 1, feature: None },
            GlyphCell { ch: 'B', gid: 2, feature: Some("salt".to_owned()) },
            GlyphCell { ch: 'C', gid: 3, feature: None },
        ];
        let rig = Rig { app, cells, texture, cols: 2, pick_on_click, picks: Vec::new(), selected: None, grid_rect: Rect::NOTHING };
        let mut h = Harness::builder().with_context(ctx).with_size(vec2(300.0, 200.0)).with_step_dt(1.0 / 60.0).with_max_steps(100).build_ui_state(
            |ui, rig: &mut Rig| {
                let grid =
                    GlyphGrid::new("Glyphs".to_owned(), "en", rig.cells.clone(), rig.cols, rig.texture.clone()).pick_on_click(rig.pick_on_click);
                let out = grid.id_salt("glyph_grid").show(ui);
                rig.grid_rect = out.response.rect;
                if let Some(pick) = out.picked {
                    rig.picks.push(pick);
                }
                if let Some(selected) = out.selected {
                    rig.selected = Some(selected);
                }
            },
            rig,
        );
        h.input_mut().max_texture_side = Some(8192);
        steps(&mut h, 3);
        h
    }

    fn steps(h: &mut Harness<'_, Rig>, count: usize) {
        for _ in 0..count {
            let mut raw = std::mem::take(h.input_mut());
            let ctx = h.ctx.clone();
            h.state_mut().app.raw_input_hook(&ctx, &mut raw);
            *h.input_mut() = raw;
            h.step();
        }
    }
    fn event(h: &mut Harness<'_, Rig>, event: Event) {
        h.input_mut().events.push(event);
        steps(h, 1);
    }
    fn pointer(h: &mut Harness<'_, Rig>, pos: egui::Pos2, pressed: bool) {
        event(h, Event::PointerMoved(pos));
        event(h, Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    fn click_at(h: &mut Harness<'_, Rig>, pos: egui::Pos2) {
        pointer(h, pos, true);
        pointer(h, pos, false);
        steps(h, 2);
    }
    fn cell_center(h: &Harness<'_, Rig>, at: usize) -> egui::Pos2 {
        let rig = h.state();
        let cols = rig.cols as usize;
        rig.grid_rect.min + vec2((at % cols) as f32 * CELL + CELL * 0.5, (at / cols) as f32 * CELL + CELL * 0.5)
    }
    fn alternate() -> GlyphPick {
        GlyphPick { ch: 'B', feature: Some("salt".to_owned()) }
    }

    #[test]
    fn pick_on_click_single_click_picks_the_alternate_once() {
        let mut h = harness(true);
        let at = cell_center(&h, 1);
        click_at(&mut h, at);
        assert_eq!(h.state().picks, [alternate()], "a single click picks the cell's glyph with its feature");
        assert_eq!(h.state().selected, Some(alternate()));
    }

    #[test]
    fn pick_on_click_double_click_picks_once() {
        let mut h = harness(true);
        let at = cell_center(&h, 1);
        click_at(&mut h, at);
        assert_eq!(h.state().picks, [alternate()], "the first click picks");
        click_at(&mut h, at);
        steps(&mut h, 2);
        assert_eq!(h.state().picks, [alternate()], "the second press and release of a double click do not pick again");
    }

    #[test]
    fn select_on_click_keeps_single_click_to_select_only() {
        let mut h = harness(false);
        let at = cell_center(&h, 1);
        click_at(&mut h, at);
        assert!(h.state().picks.is_empty(), "the Glyphs panel selects on a single click without picking");
        assert_eq!(h.state().selected, Some(alternate()));
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[cfg(test)]
mod successor_tests;
