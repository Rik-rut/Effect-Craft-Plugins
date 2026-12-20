use crate::state::AppConfig;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Effect,
    BuiltinPreset,
    UserPreset,
    Action,
}

impl ItemKind {
    pub fn section_label(self) -> &'static str {
        match self {
            Self::Effect => "Effects",
            Self::BuiltinPreset => "Presets",
            Self::UserPreset => "User Presets",
            Self::Action => "Actions",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Effect => "",
            Self::BuiltinPreset => "Preset",
            Self::UserPreset => "User",
            Self::Action => "Action",
        }
    }
}

#[derive(Clone, Debug)]
pub struct CatalogItem {
    pub key: String,
    pub kind: ItemKind,
    pub name: String,
    pub name_lower: String,
    pub category: String,
    pub category_lower: String,
    pub id_lower: String,
    pub acronym: String,
    pub target: String,
}

impl CatalogItem {
    pub fn new(
        key: impl Into<String>,
        kind: ItemKind,
        name: impl Into<String>,
        category: impl Into<String>,
        target: impl Into<String>,
        id_hint: impl Into<String>,
    ) -> Self {
        let name = name.into();
        let category = category.into();
        let target = target.into();
        let id_hint = id_hint.into();
        Self {
            key: key.into(),
            kind,
            name_lower: name.to_ascii_lowercase(),
            acronym: acronym_of(&name),
            category_lower: category.to_ascii_lowercase(),
            id_lower: id_hint.to_ascii_lowercase(),
            name,
            category,
            target,
        }
    }
}

pub fn acronym_of(text: &str) -> String {
    text.split(|c: char| matches!(c, ' ' | '-' | '_' | '/' | ':' | '&'))
        .filter_map(|w| w.chars().next())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub fn fuzzy_subseq_score(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut qi = 0usize;
    let mut score = 0i32;
    let mut prev_match: Option<usize> = None;

    for (ti, &ch) in t.iter().enumerate() {
        if qi < q.len() && ch == q[qi] {
            let mut bonus = 10;
            if ti == 0 {
                bonus += 25;
            } else if matches!(t[ti - 1], ' ' | '-' | '_' | '/' | ':') {
                bonus += 18;
            }
            if prev_match == Some(ti.saturating_sub(1)) && ti > 0 {
                bonus += 16;
            }
            score += bonus;
            prev_match = Some(ti);
            qi += 1;
        }
    }

    if qi < q.len() {
        return None;
    }
    let gap_penalty = ((t.len().saturating_sub(q.len())) as i32) / 2;
    Some((score - gap_penalty).max(1))
}

pub fn score_item(item: &CatalogItem, raw_query: &str, cfg: &AppConfig) -> Option<i32> {
    let q = raw_query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return None;
    }

    let alias = cfg.aliases.get(&item.key).map(String::as_str).unwrap_or("");
    let fav_boost = if cfg.is_favorite(&item.key) { 250 } else { 0 };
    let rec_boost = cfg
        .recent
        .iter()
        .position(|k| k == &item.key)
        .map(|idx| 100 - (idx as i32) * 5)
        .unwrap_or(0);

    let base = if !alias.is_empty() && alias == q {
        2000
    } else if item.name_lower == q {
        1200
    } else if !alias.is_empty() && alias.starts_with(&q) {
        850
    } else if item.name_lower.starts_with(&q) {
        620
    } else if !alias.is_empty() && alias.contains(&q) {
        520
    } else if !item.acronym.is_empty() && item.acronym == q {
        500
    } else if !item.acronym.is_empty() && item.acronym.starts_with(&q) {
        440
    } else {
        let hay = format!("{} {} {} {}", item.name_lower, item.category_lower, item.id_lower, alias);
        let words: Vec<&str> = q.split_whitespace().collect();
        if !words.is_empty() && words.iter().all(|w| hay.contains(w)) {
            match item.name_lower.find(words[0]) {
                Some(idx) => 360 - (idx as i32).min(120),
                None => 180,
            }
        } else if let Some(sub) = fuzzy_subseq_score(&q, &item.name_lower) {
            100 + sub.min(240)
        } else if !alias.is_empty()
            && let Some(sub_a) = fuzzy_subseq_score(&q, alias)
        {
            140 + sub_a.min(220)
        } else {
            return None;
        }
    };

    Some(base + fav_boost + rec_boost)
}

pub fn search_catalog<'a>(
    catalog: &'a [CatalogItem],
    query: &str,
    cfg: &AppConfig,
    limit: usize,
) -> Vec<&'a CatalogItem> {
    let mut scored: Vec<(i32, &'a CatalogItem)> = catalog
        .iter()
        .filter_map(|item| score_item(item, query, cfg).map(|s| (s, item)))
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name_lower.cmp(&b.1.name_lower)));
    scored.into_iter().take(limit).map(|(_, item)| item).collect()
}

pub fn builtin_actions() -> Vec<CatalogItem> {
    vec![
        CatalogItem::new("act:copyFrame", ItemKind::Action, "Copy Frame to Clipboard", "Export", "__copyFrame__", "copy frame clipboard snapshot"),
        CatalogItem::new("act:savePng", ItemKind::Action, "Save Frame as PNG", "Export", "__savePng__", "save export png frame image"),
        CatalogItem::new("act:savePreset", ItemKind::Action, "Save Selection as Preset", "Preset", "__savePreset__", "save ecpreset preset"),
        CatalogItem::new("act:newNull", ItemKind::Action, "New Null Object", "Layer", "__newNull__", "null"),
        CatalogItem::new("act:newAdjustment", ItemKind::Action, "New Adjustment Layer", "Layer", "__newAdjustment__", "adj adjustment"),
        CatalogItem::new("act:newSolid", ItemKind::Action, "New Solid Layer", "Layer", "__newSolid__", "solid"),
        CatalogItem::new("act:newText", ItemKind::Action, "New Text Layer", "Layer", "__newText__", "text type"),
        CatalogItem::new("act:newShape", ItemKind::Action, "New Shape Layer", "Layer", "__newShape__", "shape rect"),
        CatalogItem::new("act:precompose", ItemKind::Action, "Pre-compose Selected", "Layer", "__precompose__", "precomp precompose"),
        CatalogItem::new("act:centerAnchor", ItemKind::Action, "Center Anchor Point", "Transform", "__centerAnchor__", "anchor center"),
        CatalogItem::new("act:centerLayer", ItemKind::Action, "Center Layer in Comp", "Transform", "__centerLayer__", "center layer"),
        CatalogItem::new("act:fitComp", ItemKind::Action, "Fit Layer to Comp", "Transform", "__fitComp__", "fit comp"),
        CatalogItem::new("act:resetTransform", ItemKind::Action, "Reset Transform", "Transform", "__resetTransform__", "reset transform"),
        CatalogItem::new("act:duplicate", ItemKind::Action, "Duplicate Selected", "Edit", "__duplicate__", "duplicate dup"),
        CatalogItem::new("act:splitLayer", ItemKind::Action, "Split Layer at CTI", "Edit", "__splitLayer__", "split cut"),
        CatalogItem::new("act:purge", ItemKind::Action, "Purge All Memory & Cache", "Memory", "__purge__", "purge cache clear"),
    ]
}

pub fn scan_user_presets(dir: &str) -> Vec<CatalogItem> {
    let dir = dir.trim();
    if dir.is_empty() {
        return Vec::new();
    }
    let root = Path::new(dir);
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let cat = path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "User Presets".into());
            if let Ok(sub) = fs::read_dir(&path) {
                for s in sub.flatten() {
                    let sp = s.path();
                    if sp.extension().is_some_and(|e| e.eq_ignore_ascii_case("ecpreset")) {
                        push_preset(&mut out, &sp, &cat);
                    }
                }
            }
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ecpreset")) {
            push_preset(&mut out, &path, "User Presets");
        }
    }
    out.sort_by(|a, b| a.name_lower.cmp(&b.name_lower));
    out
}

fn push_preset(out: &mut Vec<CatalogItem>, path: &Path, category: &str) {
    let full = path.to_string_lossy().to_string();
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| full.clone());
    out.push(CatalogItem::new(format!("up:{full}"), ItemKind::UserPreset, name.clone(), category, full, name));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_ranks_above_name_and_acronym_matches() {
        let mut cfg = AppConfig::default();
        cfg.set_alias("fx:ec.blur.gaussian", "cc");

        let catalog = vec![
            CatalogItem::new("fx:ec.color.change", ItemKind::Effect, "Change Color", "Color Correction", "ec.color.change", "ec.color.change"),
            CatalogItem::new("fx:ec.blur.gaussian", ItemKind::Effect, "Gaussian Blur", "Blur & Sharpen", "ec.blur.gaussian", "ec.blur.gaussian"),
            CatalogItem::new("fx:ec.blur.fastbox", ItemKind::Effect, "Fast Box Blur", "Blur & Sharpen", "ec.blur.fastbox", "ec.blur.fastbox"),
        ];

        assert!(search_catalog(&catalog, "", &cfg, 10).is_empty());

        let cc = search_catalog(&catalog, "cc", &cfg, 10);
        assert_eq!(cc[0].name, "Gaussian Blur");

        let gb = search_catalog(&catalog, "gb", &cfg, 10);
        assert_eq!(gb[0].name, "Gaussian Blur");

        let fb = search_catalog(&catalog, "fast blur", &cfg, 10);
        assert_eq!(fb[0].name, "Fast Box Blur");
    }
}
