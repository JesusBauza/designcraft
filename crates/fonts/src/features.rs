//! The OpenType features a font offers (its GSUB and GPOS feature lists) and the names it gives
//! its stylistic sets, for the Typography panel to show only what the selected fonts can do.

use std::collections::{BTreeMap, BTreeSet};

use skrifa::MetadataProvider;
use skrifa::raw::TableProvider;
use skrifa::raw::tables::layout::FeatureParams;

use crate::FontFace;

/// What one font's layout tables offer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FontFeatures {
    /// The feature tags its GSUB and GPOS tables define, such as `liga` or `ss01`.
    pub tags: BTreeSet<String>,
    /// The name each stylistic set (1 to 20) gives itself, from its feature parameters.
    pub stylistic_sets: BTreeMap<u32, String>,
}

/// An alternate glyph a font substitutes for a character under one OpenType feature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlternateGlyph {
    pub ch: char,
    pub gid: u32,
    pub feature: String,
}

/// Features shaping turns on by itself (the same set `designcraft_doc::otf` uses).
fn default_on(tag: &str) -> bool {
    matches!(tag, "calt" | "liga" | "locl" | "mark")
}

/// For each mapped character of `face` whose glyph changes when one of the OpenType `tags` is on:
/// one entry per character and tag that substitutes a different glyph, with the base character, the
/// substituted glyph id, and the tag that gives it. The same (character, glyph id) may appear under
/// more than one tag, in `tags` order; callers group by category and may dedup by glyph. Entries are
/// sorted by character (within a character, in `tags` order). Tags the face does not offer are
/// ignored.
pub fn alternate_glyphs(face: &FontFace, tags: &[String]) -> Vec<AlternateGlyph> {
    let offered = font_features(face).tags;
    let active: Vec<(String, harfrust::Feature)> = tags
        .iter()
        .filter(|tag| offered.contains(tag.as_str()))
        .filter_map(|tag| {
            let key = if default_on(tag) { format!("-{tag}") } else { tag.clone() };
            crate::feature(&key).map(|f| (tag.clone(), f))
        })
        .collect();
    if active.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (ch, _) in face.chars() {
        if ch.is_control() || ch.is_whitespace() {
            continue;
        }
        let s = ch.to_string();
        let base = crate::shape(face, &s, &[], |c| c);
        if base.len() != 1 || base[0].gid == 0 {
            continue;
        }
        let base_gid = base[0].gid;
        for (tag, feat) in &active {
            let shaped = crate::shape(face, &s, std::slice::from_ref(feat), |c| c);
            if shaped.len() != 1 {
                continue;
            }
            let gid = shaped[0].gid;
            if gid == base_gid || gid == 0 {
                continue;
            }
            let gid = if default_on(tag) { base_gid } else { gid };
            if gid == 0 {
                continue;
            }
            out.push(AlternateGlyph { ch, gid, feature: tag.clone() });
        }
    }
    out.sort_by_key(|a| a.ch);
    out
}

/// The features `face` offers. A face without layout tables offers none.
pub fn font_features(face: &FontFace) -> FontFeatures {
    let mut out = FontFeatures::default();
    let Some(font) = face.skrifa() else { return out };
    let mut lists = Vec::new();
    if let Ok(gsub) = font.gsub()
        && let Ok(list) = gsub.feature_list()
    {
        lists.push(list);
    }
    if let Ok(gpos) = font.gpos()
        && let Ok(list) = gpos.feature_list()
    {
        lists.push(list);
    }
    for list in &lists {
        for record in list.feature_records() {
            let tag = record.feature_tag().to_string();
            let set = tag.strip_prefix("ss").and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=20).contains(n));
            if let Some(set) = set
                && !out.stylistic_sets.contains_key(&set)
                && let Ok(feature) = record.feature(list.offset_data())
                && let Some(Ok(FeatureParams::StylisticSet(params))) = feature.feature_params()
                && let Some(name) = font.localized_strings(params.ui_name_id()).english_or_first().map(|s| s.to_string()).filter(|s| !s.is_empty())
            {
                out.stylistic_sets.insert(set, name);
            }
            out.tags.insert(tag);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// Bundled fonts only (no system fonts), as the fonts crate's other tests do.
    fn bundled_db() -> crate::FontDb {
        let db = crate::FontDb::with_font_dirs(Vec::new());
        db.set_system_fallback(false);
        db
    }

    const CANDIDATE_TAGS: &[&str] = &[
        "salt", "aalt", "swsh", "titl", "smcp", "c2sc", "onum", "lnum", "tnum", "pnum", "frac", "ordn", "sups", "subs", "zero", "hist", "dlig",
        "ss01", "ss02", "ss03", "ss04", "ss05", "ss06", "ss07", "ss08", "ss09", "ss10", "ss11", "ss12", "ss13", "ss14", "ss15", "ss16", "ss17",
        "ss18", "ss19", "ss20",
    ];

    #[test]
    fn bundled_fonts_expose_single_character_alternates() {
        let db = bundled_db();
        let mut faces = 0usize;
        let mut multi_chars = 0usize;
        let mut shared_gid_entries = 0usize;
        for family in db.families() {
            for style in db.styles(&family) {
                let face = db.face(&family, &style);
                // Tags the face does not offer are ignored.
                assert!(alternate_glyphs(&face, &["zzzz".to_string()]).is_empty(), "{family} {style}");
                let offered = font_features(&face);
                let tags: Vec<String> = CANDIDATE_TAGS.iter().filter(|tag| offered.tags.contains(**tag)).map(|tag| (*tag).to_string()).collect();
                if tags.is_empty() {
                    continue;
                }
                let alts = alternate_glyphs(&face, &tags);
                if alts.is_empty() {
                    continue;
                }
                faces += 1;
                let mut seen = HashSet::new();
                let mut multi_tag_characters = 0usize;
                for a in &alts {
                    assert!(tags.contains(&a.feature), "{family} {style}: {a:?}");
                    assert_ne!(a.gid, face.glyph_for(a.ch), "{family} {style}: {a:?}");
                    assert!(seen.insert((a.ch, a.feature.as_str())), "{family} {style}: duplicate (character, tag): {a:?}");
                }
                assert!(alts.windows(2).all(|w| w[0].ch <= w[1].ch), "{family} {style}: not sorted by character");
                let mut i = 0;
                while i < alts.len() {
                    let mut j = i + 1;
                    while j < alts.len() && alts[j].ch == alts[i].ch {
                        j += 1;
                    }
                    let group = &alts[i..j];
                    if group.len() > 1 {
                        multi_tag_characters += 1;
                    }
                    let positions: Vec<usize> = group.iter().map(|a| tags.iter().position(|tag| tag == &a.feature).unwrap_or(usize::MAX)).collect();
                    assert!(positions.windows(2).all(|w| w[0] < w[1]), "{family} {style}: {} entries not in tag order: {group:?}", group[0].ch);
                    let mut seen_gids = HashSet::new();
                    for a in group {
                        if seen_gids.insert(a.gid) {
                            continue;
                        }
                        // Two tags may substitute the same glyph; both keep their entry, in tag order.
                        let same: Vec<&AlternateGlyph> = group.iter().filter(|b| b.gid == a.gid).collect();
                        let distinct_tags: HashSet<&str> = same.iter().map(|b| b.feature.as_str()).collect();
                        assert!(same.len() >= 2 && same.len() == distinct_tags.len(), "{family} {style}: {group:?}");
                        shared_gid_entries += 1;
                    }
                    i = j;
                }
                multi_chars += multi_tag_characters;
            }
        }
        assert!(faces > 0, "no bundled font offers a single-character substitution feature among {CANDIDATE_TAGS:?}");
        assert!(multi_chars > 0, "no bundled font has a character with more than one substituted glyph among {CANDIDATE_TAGS:?}");
        assert!(shared_gid_entries > 0, "no bundled font has a character where two candidate tags substitute the same glyph");
    }

    #[test]
    fn unsupported_or_empty_tags_yield_no_alternates() {
        let db = bundled_db();
        let face = db.face(crate::DEFAULT_FAMILY, "Regular");
        assert!(alternate_glyphs(&face, &[]).is_empty());
        assert!(alternate_glyphs(&face, &["zzzz".to_string(), "nope".to_string()]).is_empty());
        // An offered tag list with only default-on tags that cause no single-character change stays empty.
        assert!(alternate_glyphs(&face, &["liga".to_string(), "mark".to_string()]).is_empty());
    }
}
