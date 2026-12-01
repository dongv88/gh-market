use std::sync::OnceLock;

use crate::models::AppCard;

const SEED_JSON: &str = include_str!("seed.json");

/// 内置快照：GitHub 限流或断网时保底展示，同时充当手工校订词典。
pub fn apps() -> &'static Vec<AppCard> {
    static SEED: OnceLock<Vec<AppCard>> = OnceLock::new();
    SEED.get_or_init(|| {
        let mut v: Vec<AppCard> = serde_json::from_str(SEED_JSON).unwrap_or_default();
        for a in v.iter_mut() {
            a.source = "seed".into();
        }
        v
    })
}

pub fn find(full_name: &str) -> Option<&'static AppCard> {
    let lower = full_name.to_lowercase();
    apps().iter().find(|a| a.full_name.to_lowercase() == lower)
}

pub fn curated_zh(full_name: &str) -> Option<String> {
    find(full_name).and_then(|a| a.description_zh.clone())
}

pub fn curated_name(full_name: &str) -> Option<&'static str> {
    find(full_name).map(|a| a.name.as_str())
}

pub fn curated_category(full_name: &str) -> Option<&'static str> {
    find(full_name).map(|a| a.category.as_str())
}

pub fn curated_pricing(full_name: &str) -> Option<&'static str> {
    find(full_name).map(|a| a.pricing.as_str())
}
