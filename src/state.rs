use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tauri::Manager;
use tokio::sync::{Mutex, RwLock};

use crate::models::{InstalledApp, RateInfo, Settings};

pub struct CacheEntry {
    pub at: Instant,
    pub value: Value,
}

pub struct Paths {
    pub root: PathBuf,
    pub cache: PathBuf,
    pub downloads: PathBuf,
}

impl Paths {
    pub fn new(app: &tauri::AppHandle) -> Result<Self, String> {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|e| format!("无法定位应用数据目录：{e}"))?;
        let cache = root.join("cache");
        std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
        let downloads = app
            .path()
            .download_dir()
            .unwrap_or_else(|_| root.join("downloads"))
            .join("GitHubMarket");
        std::fs::create_dir_all(&downloads).map_err(|e| e.to_string())?;
        Ok(Self {
            root,
            cache,
            downloads,
        })
    }
}

pub struct AppState {
    pub http: reqwest::Client,
    pub dirs: Paths,
    pub settings: RwLock<Settings>,
    pub installed: Mutex<Vec<InstalledApp>>,
    pub mem: Mutex<HashMap<String, CacheEntry>>,
    pub trans_cache: Mutex<HashMap<String, String>>,
    pub rate: Mutex<RateInfo>,
    pub prefer_proxy: AtomicBool,
    pub env_token: Option<String>,
}

impl AppState {
    pub fn new(app: &tauri::AppHandle) -> Result<Self, String> {
        let dirs = Paths::new(app)?;
        let http = reqwest::Client::builder()
            .user_agent("gh-market/0.1 (+https://github.com)")
            .timeout(Duration::from_secs(25))
            .connect_timeout(Duration::from_secs(12))
            .build()
            .map_err(|e| e.to_string())?;

        let mut settings = load_json::<Settings>(&dirs.root.join("settings.json"))
            .unwrap_or_default();
        normalize_settings(&mut settings);

        let installed = load_json::<Vec<InstalledApp>>(&dirs.root.join("installed.json"))
            .unwrap_or_default();

        let trans_cache = load_json::<HashMap<String, String>>(&dirs.root.join("translations.json"))
            .unwrap_or_default();

        let env_token = std::env::var("GITHUB_TOKEN")
            .ok()
            .or_else(|| std::env::var("GH_TOKEN").ok())
            .filter(|t| !t.trim().is_empty());

        Ok(Self {
            http,
            dirs,
            settings: RwLock::new(settings),
            installed: Mutex::new(installed),
            mem: Mutex::new(HashMap::new()),
            trans_cache: Mutex::new(trans_cache),
            rate: Mutex::new(RateInfo {
                remaining: -1,
                limit: 60,
                reset: 0,
                authenticated: false,
                via_proxy: false,
            }),
            prefer_proxy: AtomicBool::new(false),
            env_token,
        })
    }

    pub fn settings_path(&self) -> PathBuf {
        self.dirs.root.join("settings.json")
    }

    pub async fn settings_snapshot(&self) -> Settings {
        self.settings.read().await.clone()
    }

    pub async fn effective_token(&self) -> Option<String> {
        let s = self.settings.read().await;
        let t = s.token.trim().to_string();
        if !t.is_empty() {
            Some(t)
        } else {
            self.env_token.clone()
        }
    }

    pub async fn save_settings(&self, s: Settings) -> Result<Settings, String> {
        let mut s = s;
        normalize_settings(&mut s);
        write_json(&self.settings_path(), &s)?;
        *self.settings.write().await = s.clone();
        Ok(s)
    }

    pub async fn save_installed(&self) -> Result<(), String> {
        let items = self.installed.lock().await.clone();
        write_json(&self.dirs.root.join("installed.json"), &items)
    }

    pub async fn save_translations(&self) {
        let map = self.trans_cache.lock().await.clone();
        let _ = write_json(&self.dirs.root.join("translations.json"), &map);
    }

    pub async fn cache_get(&self, key: &str, ttl: Duration) -> Option<Value> {
        // 内存键带版本前缀；磁盘键由 cache_disk_get 自己加前缀，避免重复拼接。
        let mem_key = versioned_key(key);
        {
            let mem = self.mem.lock().await;
            if let Some(entry) = mem.get(&mem_key) {
                if entry.at.elapsed() < ttl {
                    return Some(entry.value.clone());
                }
            }
        }
        if let Some(value) = self.cache_disk_get(key, Some(ttl)).await {
            self.mem.lock().await.insert(
                mem_key,
                CacheEntry {
                    at: Instant::now(),
                    value: value.clone(),
                },
            );
            return Some(value);
        }
        None
    }

    pub async fn cache_disk_get(&self, key: &str, ttl: Option<Duration>) -> Option<Value> {
        let key = versioned_key(key);
        let path = self.dirs.cache.join(format!("{}.json", hash_key(&key)));
        let raw = std::fs::read_to_string(path).ok()?;
        let v: Value = serde_json::from_str(&raw).ok()?;
        let at = v.get("at")?.as_u64()?;
        if let Some(ttl) = ttl {
            let now = now_secs();
            if now.saturating_sub(at) > ttl.as_secs() {
                return None;
            }
        }
        v.get("value").cloned()
    }

    pub async fn cache_put(&self, key: &str, value: &Value) {
        let key = versioned_key(key);
        self.mem.lock().await.insert(
            key.clone(),
            CacheEntry {
                at: Instant::now(),
                value: value.clone(),
            },
        );
        let payload = serde_json::json!({ "at": now_secs(), "value": value });
        let _ = write_json(&self.dirs.cache.join(format!("{}.json", hash_key(&key))), &payload);
    }
}

pub fn normalize_settings(s: &mut Settings) {
    if s.locale != "zh" && s.locale != "en" {
        s.locale = "zh".into();
    }
    if s.theme != "dark" && s.theme != "light" {
        s.theme = "light".into();
    }
    if !matches!(s.translate_provider.as_str(), "auto" | "llm" | "google" | "off") {
        s.translate_provider = "auto".into();
    }
    if s.llm_base.trim().is_empty() {
        s.llm_base = "https://api.openai.com/v1".into();
    }
    if s.llm_model.trim().is_empty() {
        s.llm_model = "gpt-4o-mini".into();
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 缓存结构变更（例如分类体系调整）时提升版本号，旧缓存自动失效。
const CACHE_VERSION: &str = "v2";

fn versioned_key(key: &str) -> String {
    format!("{CACHE_VERSION}:{key}")
}

pub fn hash_key(key: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in key.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub fn load_json<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Option<T> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn write_json<T: serde::Serialize>(path: &std::path::Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}
