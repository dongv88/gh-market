use serde::{Deserialize, Serialize};

/// 卡片与详情共用的应用模型。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppCard {
    pub full_name: String,
    pub name: String,
    pub owner: String,
    pub description_en: String,
    pub description_zh: Option<String>,
    pub stars: u64,
    pub forks: u64,
    pub language: Option<String>,
    pub topics: Vec<String>,
    /// privacy | media | productivity | networking | devtools | other
    pub category: String,
    /// free | paid
    pub pricing: String,
    pub license: Option<String>,
    pub updated_at: Option<String>,
    pub avatar_url: Option<String>,
    pub html_url: String,
    pub open_issues: u64,
    pub homepage: Option<String>,
    /// live | cache | seed
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RateInfo {
    pub remaining: i64,
    pub limit: i64,
    pub reset: i64,
    pub authenticated: bool,
    pub via_proxy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub items: Vec<AppCard>,
    pub total: u64,
    pub source: String,
    /// rate_limited | offline | releases_unavailable
    pub notice: Option<String>,
    pub rate: RateInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryCounts {
    pub counts: std::collections::HashMap<String, u32>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    pub download_count: u64,
    pub content_type: Option<String>,
    pub url: String,
    pub recommended: bool,
    /// installer | archive | checksum | other
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    pub name: Option<String>,
    pub published_at: Option<String>,
    pub prerelease: bool,
    pub draft: bool,
    pub url: String,
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoDetail {
    #[serde(flatten)]
    pub card: AppCard,
    pub releases: Vec<Release>,
    pub subscribers: u64,
    pub default_branch: Option<String>,
    pub archived: bool,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub full_name: String,
    pub name: String,
    pub tag: String,
    pub asset: String,
    pub path: String,
    pub size: u64,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub locale: String,
    pub theme: String,
    pub token: String,
    pub auto_proxy: bool,
    /// auto | llm | google | off
    pub translate_provider: String,
    pub llm_base: String,
    pub llm_model: String,
    pub llm_key: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            locale: "zh".into(),
            theme: "light".into(),
            token: String::new(),
            auto_proxy: true,
            translate_provider: "auto".into(),
            llm_base: "https://api.openai.com/v1".into(),
            llm_model: "gpt-4o-mini".into(),
            llm_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate: Option<RateInfo>,
}

impl ApiError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            rate: None,
        }
    }

    pub fn with_rate(mut self, rate: RateInfo) -> Self {
        self.rate = Some(rate);
        self
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

impl From<reqwest::Error> for ApiError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            ApiError::new("timeout", "请求 GitHub 超时，请检查网络或开启镜像加速。")
        } else {
            ApiError::new("network", format!("网络请求失败：{e}"))
        }
    }
}

impl From<std::io::Error> for ApiError {
    fn from(e: std::io::Error) -> Self {
        ApiError::new("io", e.to_string())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallProgress {
    pub id: String,
    pub full_name: String,
    pub asset: String,
    pub received: u64,
    pub total: u64,
    pub done: bool,
    pub error: Option<String>,
    pub path: Option<String>,
}
