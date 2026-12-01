use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

use crate::models::{
    ApiError, AppCard, Asset, CategoryCounts, InstallProgress, InstalledApp, RateInfo,
    Release, RepoDetail, SearchResult,
};
use crate::seed;
use crate::state::{now_secs, AppState};

/// 分类参考 Komi Store 的 TopicCategory：隐私、媒体、效率、网络、开发工具。
pub const CATEGORIES: [&str; 5] = ["privacy", "media", "productivity", "networking", "devtools"];

const DIRECT_BASE: &str = "https://api.github.com";
const PROXY_BASE: &str = "https://gh-proxy.com/https://api.github.com";

struct GhResp {
    body: Value,
    rate: RateInfo,
}

fn header_i64(resp: &reqwest::Response, name: &str) -> Option<i64> {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<i64>().ok())
}

impl AppState {
    async fn gh_request(
        &self,
        path: &str,
        params: &[(&str, String)],
    ) -> Result<GhResp, ApiError> {
        let settings = self.settings_snapshot().await;
        let token = self.effective_token().await;

        let mut candidates: Vec<(String, bool)> = Vec::new();
        if settings.auto_proxy && self.prefer_proxy.load(Ordering::Relaxed) {
            candidates.push((PROXY_BASE.to_string(), true));
            candidates.push((DIRECT_BASE.to_string(), false));
        } else {
            candidates.push((DIRECT_BASE.to_string(), false));
            if settings.auto_proxy {
                candidates.push((PROXY_BASE.to_string(), true));
            }
        }

        let mut last: Option<ApiError> = None;

        for (base, via_proxy) in candidates {
            let mut url = match reqwest::Url::parse(&format!("{base}{path}")) {
                Ok(u) => u,
                Err(e) => {
                    last = Some(ApiError::new("bad_url", e.to_string()));
                    continue;
                }
            };
            if !params.is_empty() {
                let mut qp = url.query_pairs_mut();
                for (k, v) in params {
                    qp.append_pair(k, v);
                }
            }

            let mut req = self
                .http
                .get(url)
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28")
                .timeout(Duration::from_secs(18));
            // 令牌只发给官方 API，绝不经过第三方镜像
            if !via_proxy {
                if let Some(t) = &token {
                    req = req.bearer_auth(t);
                }
            }

            match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    let code = status.as_u16();
                    let rate = RateInfo {
                        remaining: header_i64(&resp, "x-ratelimit-remaining").unwrap_or(-1),
                        limit: header_i64(&resp, "x-ratelimit-limit").unwrap_or(60),
                        reset: header_i64(&resp, "x-ratelimit-reset").unwrap_or(0),
                        authenticated: token.is_some() && !via_proxy,
                        via_proxy,
                    };
                    *self.rate.lock().await = rate.clone();

                    if status.is_success() {
                        let body = resp
                            .json::<Value>()
                            .await
                            .map_err(|e| ApiError::new("bad_json", e.to_string()))?;
                        self.prefer_proxy.store(via_proxy, Ordering::Relaxed);
                        return Ok(GhResp { body, rate });
                    }

                    let text = resp.text().await.unwrap_or_default();
                    let msg = serde_json::from_str::<Value>(&text)
                        .ok()
                        .and_then(|v| {
                            v.get("message")
                                .and_then(|m| m.as_str())
                                .map(|s| s.to_string())
                        })
                        .unwrap_or_else(|| text.chars().take(200).collect());

                    if code == 404 {
                        return Err(ApiError::new("not_found", msg).with_rate(rate));
                    }
                    if code == 401 {
                        return Err(
                            ApiError::new("bad_token", "GitHub Token 无效或已过期").with_rate(rate)
                        );
                    }
                    if code == 403 || code == 429 {
                        let code_s = if rate.remaining == 0 {
                            "rate_limited"
                        } else {
                            "forbidden"
                        };
                        last = Some(ApiError::new(code_s, msg).with_rate(rate));
                        continue;
                    }
                    last = Some(
                        ApiError::new("http_error", format!("GitHub 返回 {code}：{msg}"))
                            .with_rate(rate),
                    );
                    if code >= 500 {
                        continue;
                    }
                    return Err(last.unwrap());
                }
                Err(e) => {
                    last = Some(ApiError::from(e));
                    continue;
                }
            }
        }

        Err(last.unwrap_or_else(|| ApiError::new("network", "无法连接 GitHub API")))
    }

    // ---------------------------------------------------------------- 搜索

    pub async fn search(
        &self,
        query: String,
        category: Option<String>,
        sort: String,
        page: u32,
    ) -> SearchResult {
        let text = sanitize_query(&query);
        let cat = category.filter(|c| !c.is_empty() && c != "all");
        let page = page.max(1);

        // 浏览首页：按分类各取几条实时结果合并，避免热门榜单被资料汇总类仓库占满
        if text.is_empty() && cat.is_none() && page == 1 {
            return self.browse(&sort).await;
        }

        let key = format!(
            "search:{}:{}:{}:{}",
            text,
            cat.clone().unwrap_or_default(),
            sort,
            page
        );

        if let Some(v) = self.cache_get(&key, Duration::from_secs(600)).await {
            if let Ok(mut r) = serde_json::from_value::<SearchResult>(v) {
                r.source = "cache".into();
                return r;
            }
        }

        let q = build_query(&text, cat.as_deref(), &sort);
        let mut params: Vec<(&str, String)> = vec![
            ("q", q),
            ("per_page", "30".to_string()),
            ("page", page.to_string()),
        ];
        let sort_param = match sort.as_str() {
            "stars" => Some("stars"),
            "updated" => Some("updated"),
            _ => {
                if text.is_empty() {
                    Some("stars")
                } else {
                    None
                }
            }
        };
        if let Some(s) = sort_param {
            params.push(("sort", s.to_string()));
            params.push(("order", "desc".to_string()));
        }

        match self.gh_request("/search/repositories", &params).await {
            Ok(resp) => {
                let (mut items, total) = parse_search(&resp.body);
                if text.is_empty() {
                    items.retain(|c| !is_list_repo(c));
                }
                if sort == "name" {
                    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
                }
                let result = SearchResult {
                    items,
                    total,
                    source: "live".into(),
                    notice: None,
                    rate: resp.rate.clone(),
                };
                if let Ok(v) = serde_json::to_value(&result) {
                    self.cache_put(&key, &v).await;
                }
                result
            }
            Err(err) => {
                // 先回退到任意旧缓存，再回退到内置快照
                if let Some(v) = self.cache_disk_get(&key, None).await {
                    if let Ok(mut r) = serde_json::from_value::<SearchResult>(v) {
                        r.source = "cache".into();
                        r.notice = Some(notice_code(&err).into());
                        return r;
                    }
                }
                let mut r = seed_search(&text, cat.as_deref(), &sort, page);
                r.notice = Some(notice_code(&err).into());
                r.rate = self.rate.lock().await.clone();
                r
            }
        }
    }

    /// 首页浏览：每个分类各取 5 条实时结果，合并去重后按热度展示。
    /// 这样既能保持“实时搜索”，又不会让首页被 awesome / 教程类榜单仓库占满。
    async fn browse(&self, sort: &str) -> SearchResult {
        let key = format!("browse:{sort}");
        if let Some(v) = self.cache_get(&key, Duration::from_secs(1800)).await {
            if let Ok(mut r) = serde_json::from_value::<SearchResult>(v) {
                r.source = "cache".into();
                return r;
            }
        }

        let mut merged: Vec<AppCard> = Vec::new();
        let mut seen: HashMap<String, ()> = HashMap::new();
        let mut ok = 0usize;
        let mut last_err: Option<ApiError> = None;
        let mut rate = self.rate.lock().await.clone();

        for cat in CATEGORIES {
            let q = build_query("", Some(cat), sort);
            let mut params: Vec<(&str, String)> = vec![
                ("q", q),
                ("per_page", "5".to_string()),
            ];
            let sort_param = if sort == "updated" { "updated" } else { "stars" };
            params.push(("sort", sort_param.to_string()));
            params.push(("order", "desc".to_string()));

            match self.gh_request("/search/repositories", &params).await {
                Ok(resp) => {
                    ok += 1;
                    rate = resp.rate.clone();
                    let (items, total) = parse_search(&resp.body);
                    // 与 counts() 共享缓存，避免额外请求
                    self.cache_put(&format!("count:{cat}:"), &json!(total)).await;
                    for mut card in items {
                        if is_list_repo(&card) || seen.contains_key(&card.full_name) {
                            continue;
                        }
                        if card.category == "other" {
                            card.category = cat.to_string();
                        }
                        card.source = "live".into();
                        seen.insert(card.full_name.clone(), ());
                        merged.push(card);
                    }
                }
                Err(e) => last_err = Some(e),
            }
            tokio::time::sleep(Duration::from_millis(80)).await;
        }

        if ok == 0 {
            let err = last_err.unwrap_or_else(|| ApiError::new("network", "无法连接 GitHub API"));
            let mut r = seed_search("", None, sort, 1);
            r.notice = Some(notice_code(&err).into());
            r.rate = self.rate.lock().await.clone();
            return r;
        }

        match sort {
            "updated" => merged.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
            "name" => merged.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            _ => merged.sort_by(|a, b| b.stars.cmp(&a.stars)),
        }

        let total = merged.len() as u64;
        let result = SearchResult {
            items: merged,
            total,
            source: "live".into(),
            notice: None,
            rate,
        };
        if let Ok(v) = serde_json::to_value(&result) {
            self.cache_put(&key, &v).await;
        }
        result
    }

    pub async fn counts(&self, query: String) -> CategoryCounts {
        let text = sanitize_query(&query);
        let mut counts: HashMap<String, u32> = HashMap::new();
        let mut live_hits = 0;

        for cat in CATEGORIES {
            let key = format!("count:{}:{}", cat, text);
            if let Some(v) = self.cache_get(&key, Duration::from_secs(1800)).await {
                if let Some(n) = v.as_u64() {
                    counts.insert(cat.to_string(), n as u32);
                    live_hits += 1;
                    continue;
                }
            }
            let q = build_query(&text, Some(cat), "recommended");
            let params: Vec<(&str, String)> =
                vec![("q", q), ("per_page", "1".to_string())];
            if let Ok(resp) = self.gh_request("/search/repositories", &params).await {
                let n = resp.body["total_count"].as_u64().unwrap_or(0) as u32;
                counts.insert(cat.to_string(), n);
                self.cache_put(&key, &json!(n)).await;
                live_hits += 1;
            }
            tokio::time::sleep(Duration::from_millis(70)).await;
        }

        if live_hits == 0 {
            return CategoryCounts {
                counts: seed_counts(),
                source: "seed".into(),
            };
        }
        CategoryCounts {
            counts,
            source: "live".into(),
        }
    }

    // ---------------------------------------------------------------- 详情

    pub async fn detail(&self, full_name: &str) -> Result<RepoDetail, ApiError> {
        let full = validate_full_name(full_name)?;
        let repo_key = format!("repo:{}", full.to_lowercase());

        let repo_body = match self.cache_get(&repo_key, Duration::from_secs(600)).await {
            Some(v) => v,
            None => {
                let r = self.gh_request(&format!("/repos/{full}"), &[]).await?;
                self.cache_put(&repo_key, &r.body).await;
                r.body
            }
        };

        let mut card = card_from_repo(&repo_body);
        if card.source.is_empty() {
            card.source = "live".into();
        }

        let rel_key = format!("releases:{}", full.to_lowercase());
        let mut notice: Option<String> = None;
        let releases = match self.cache_get(&rel_key, Duration::from_secs(600)).await {
            Some(v) => parse_releases(&v),
            None => {
                let params: Vec<(&str, String)> = vec![("per_page", "8".to_string())];
                match self
                    .gh_request(&format!("/repos/{full}/releases"), &params)
                    .await
                {
                    Ok(r) => {
                        self.cache_put(&rel_key, &r.body).await;
                        parse_releases(&r.body)
                    }
                    Err(e) => {
                        notice = Some(if e.code == "rate_limited" {
                            "rate_limited".into()
                        } else {
                            "releases_unavailable".into()
                        });
                        Vec::new()
                    }
                }
            }
        };

        Ok(RepoDetail {
            subscribers: repo_body["subscribers_count"].as_u64().unwrap_or(0),
            default_branch: repo_body["default_branch"].as_str().map(|s| s.to_string()),
            archived: repo_body["archived"].as_bool().unwrap_or(false),
            notice,
            releases,
            card,
        })
    }

    // ---------------------------------------------------------------- 安装

    #[allow(clippy::too_many_arguments)]
    pub async fn download(
        &self,
        app: &AppHandle,
        full_name: String,
        name: String,
        tag: String,
        asset_name: String,
        url: String,
        size: u64,
    ) -> Result<InstalledApp, ApiError> {
        let (owner, repo) = split_full_name(&full_name)?;
        if !url.starts_with("https://") {
            return Err(ApiError::new("bad_url", "只允许 https 下载地址"));
        }
        let host = url_host(&url).to_lowercase();
        let allowed = host == "github.com"
            || host == "api.github.com"
            || host.ends_with("githubusercontent.com")
            || host.ends_with("githubassets.com");
        if !allowed {
            return Err(ApiError::new("bad_url", "下载地址不在 GitHub 域名范围内"));
        }

        let id = format!("{}-{}", full_name, now_secs());
        let dir = self
            .dirs
            .downloads
            .join(format!(
                "{}__{}",
                sanitize_filename(&owner),
                sanitize_filename(&repo)
            ))
            .join(sanitize_filename(if tag.is_empty() { "latest" } else { &tag }));
        tokio::fs::create_dir_all(&dir).await?;
        let file_name = sanitize_filename(&asset_name);
        let dest = dir.join(&file_name);
        let dest_str = dest.to_string_lossy().to_string();

        let _ = app.emit(
            "install-progress",
            InstallProgress {
                id: id.clone(),
                full_name: full_name.clone(),
                asset: file_name.clone(),
                received: 0,
                total: size,
                done: false,
                error: None,
                path: Some(dest_str.clone()),
            },
        );

        let mut resp = self.http.get(&url).send().await?;
        if !resp.status().is_success() {
            let settings = self.settings_snapshot().await;
            let is_github = host == "github.com" || host == "api.github.com";
            let mut retried = false;
            if settings.auto_proxy && is_github {
                let purl = format!("https://gh-proxy.com/{url}");
                if let Ok(r2) = self.http.get(&purl).send().await {
                    if r2.status().is_success() {
                        resp = r2;
                        retried = true;
                    }
                }
            }
            if !retried {
                return Err(ApiError::new(
                    "download_failed",
                    format!("下载失败：HTTP {}", resp.status().as_u16()),
                ));
            }
        }

        let total = resp.content_length().unwrap_or(size);
        let mut file = tokio::fs::File::create(&dest).await?;
        let mut stream = resp.bytes_stream();
        let mut received: u64 = 0;
        let mut last_emit = Instant::now();
        let mut error: Option<String> = None;

        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(bytes) => {
                    if let Err(e) = file.write_all(&bytes).await {
                        error = Some(e.to_string());
                        break;
                    }
                    received += bytes.len() as u64;
                    if last_emit.elapsed() >= Duration::from_millis(160) {
                        last_emit = Instant::now();
                        let _ = app.emit(
                            "install-progress",
                            InstallProgress {
                                id: id.clone(),
                                full_name: full_name.clone(),
                                asset: file_name.clone(),
                                received,
                                total,
                                done: false,
                                error: None,
                                path: Some(dest_str.clone()),
                            },
                        );
                    }
                }
                Err(e) => {
                    error = Some(e.to_string());
                    break;
                }
            }
        }

        if error.is_none() {
            if let Err(e) = file.flush().await {
                error = Some(e.to_string());
            }
        }
        drop(file);

        if let Some(e) = error {
            let _ = tokio::fs::remove_file(&dest).await;
            let _ = app.emit(
                "install-progress",
                InstallProgress {
                    id,
                    full_name,
                    asset: file_name.clone(),
                    received,
                    total,
                    done: true,
                    error: Some(e.clone()),
                    path: Some(dest_str),
                },
            );
            return Err(ApiError::new("download_failed", e));
        }

        let record = InstalledApp {
            full_name: full_name.clone(),
            name,
            tag,
            asset: file_name,
            path: dest_str.clone(),
            size: received,
            installed_at: now_secs().to_string(),
        };

        {
            let mut installed = self.installed.lock().await;
            installed.retain(|i| i.full_name != full_name);
            installed.insert(0, record.clone());
        }
        let _ = self.save_installed().await;

        let _ = app.emit(
            "install-progress",
            InstallProgress {
                id,
                full_name,
                asset: record.asset.clone(),
                received,
                total,
                done: true,
                error: None,
                path: Some(dest_str),
            },
        );

        Ok(record)
    }
}

// -------------------------------------------------------------------- 辅助函数

fn notice_code(err: &ApiError) -> &'static str {
    match err.code.as_str() {
        "rate_limited" | "forbidden" => "rate_limited",
        _ => "offline",
    }
}

fn sanitize_query(q: &str) -> String {
    q.replace(['"', '\\', '\n', '\r'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect()
}

fn build_query(text: &str, cat: Option<&str>, sort: &str) -> String {
    let mut parts: Vec<String> = vec!["archived:false".into(), "fork:false".into()];
    if text.is_empty() {
        parts.push("stars:>1200".into());
    } else {
        parts.push("stars:>80".into());
        parts.push(format!("\"{text}\" in:name,description,readme"));
    }
    if let Some(c) = cat {
        parts.push(category_terms(c).into());
        // 分类浏览时不带关键词，把匹配范围收窄到名称和简介，避免 readme 里的
        // 偶然命中（比如文档、教程仓库）混进来。
        if text.is_empty() {
            parts.push("in:name,description".into());
        }
    }
    if sort == "updated" {
        parts.push("pushed:>2024-01-01".into());
    }
    parts.join(" ")
}

/// 注意：GitHub 搜索对 OR 组合里的引号短语非常敏感，多个引号短语会让整个
/// 查询返回 0 结果，所以这里全部使用无引号的单个关键词。
fn category_terms(cat: &str) -> &'static str {
    match cat {
        "privacy" => r#"(privacy OR encryption OR vpn OR firewall OR pgp)"#,
        "media" => r#"(music OR video OR podcast OR streaming OR player)"#,
        "productivity" => r#"(productivity OR notes OR todo OR calendar OR markdown)"#,
        "networking" => r#"(proxy OR dns OR torrent OR downloader OR ssh OR wireguard)"#,
        "devtools" => r#"(terminal OR cli OR ide OR debugger OR sdk)"#,
        _ => "",
    }
}

/// 资料汇总、教程、榜单类仓库不适合作为“可安装的应用”展示。
fn is_list_repo(c: &AppCard) -> bool {
    let name = c.name.to_lowercase();
    let desc = c.description_en.to_lowercase();
    c.topics
        .iter()
        .any(|t| t == "awesome" || t == "awesome-list")
        || name.contains("awesome")
        || desc.starts_with("a curated list")
        || desc.starts_with("a collective list")
        || desc.starts_with("a list of")
        || desc.starts_with("a collection of")
        || desc.contains("cheatsheet")
        || desc.contains("interview questions")
        || desc.contains("learning resources")
        || desc.contains("roadmap")
        || name.contains("roadmap")
        || name.contains("exercises")
        || name.contains("resources")
        || name.contains("zero-to-hero")
        || matches!(
            name.as_str(),
            "public-apis" | "build-your-own-x" | "free-programming-books" | "freecodecamp"
        )
}

fn parse_search(body: &Value) -> (Vec<AppCard>, u64) {
    let total = body["total_count"].as_u64().unwrap_or(0);
    let items = body["items"]
        .as_array()
        .map(|arr| arr.iter().map(card_from_repo).collect())
        .unwrap_or_default();
    (items, total)
}

pub fn card_from_repo(v: &Value) -> AppCard {
    let full_name = v["full_name"].as_str().unwrap_or_default().to_string();
    let owner = v["owner"]["login"].as_str().unwrap_or_default().to_string();
    let repo_name = v["name"].as_str().unwrap_or_default().to_string();
    let description_en = clean_description(v["description"].as_str().unwrap_or_default());
    let topics: Vec<String> = v["topics"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let name = seed::curated_name(&full_name)
        .map(|s| s.to_string())
        .unwrap_or_else(|| pretty_name(&repo_name));
    let category = seed::curated_category(&full_name)
        .map(|s| s.to_string())
        .unwrap_or_else(|| detect_category(&topics, &description_en, &repo_name));
    let pricing = seed::curated_pricing(&full_name)
        .map(|s| s.to_string())
        .unwrap_or_else(|| "free".into());
    let description_zh = seed::curated_zh(&full_name);

    let license = v["license"]["spdx_id"]
        .as_str()
        .filter(|s| *s != "NOASSERTION")
        .map(|s| s.to_string());
    let homepage = v["homepage"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string());

    AppCard {
        full_name,
        name,
        owner,
        description_en,
        description_zh,
        stars: v["stargazers_count"].as_u64().unwrap_or(0),
        forks: v["forks_count"].as_u64().unwrap_or(0),
        language: v["language"].as_str().map(|s| s.to_string()),
        topics,
        category,
        pricing,
        license,
        updated_at: v["pushed_at"].as_str().map(|s| s.to_string()),
        avatar_url: v["owner"]["avatar_url"].as_str().map(|s| s.to_string()),
        html_url: v["html_url"].as_str().unwrap_or_default().to_string(),
        open_issues: v["open_issues_count"].as_u64().unwrap_or(0),
        homepage,
        source: "live".into(),
    }
}

fn parse_releases(v: &Value) -> Vec<Release> {
    let arr = match v.as_array() {
        Some(a) => a,
        None => return Vec::new(),
    };
    arr.iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .map(|r| {
            let mut assets: Vec<Asset> = r["assets"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .map(|a| {
                            let name = a["name"].as_str().unwrap_or_default().to_string();
                            Asset {
                                kind: asset_kind(&name).to_string(),
                                name,
                                size: a["size"].as_u64().unwrap_or(0),
                                download_count: a["download_count"].as_u64().unwrap_or(0),
                                content_type: a["content_type"].as_str().map(|s| s.to_string()),
                                url: a["browser_download_url"]
                                    .as_str()
                                    .unwrap_or_default()
                                    .to_string(),
                                recommended: false,
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();

            if let Some(best) = best_asset_index(&assets) {
                assets[best].recommended = true;
            }
            assets.sort_by(|a, b| {
                b.recommended
                    .cmp(&a.recommended)
                    .then(b.download_count.cmp(&a.download_count))
            });

            Release {
                tag: r["tag_name"].as_str().unwrap_or_default().to_string(),
                name: r["name"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string()),
                published_at: r["published_at"].as_str().map(|s| s.to_string()),
                prerelease: r["prerelease"].as_bool().unwrap_or(false),
                draft: r["draft"].as_bool().unwrap_or(false),
                url: r["html_url"].as_str().unwrap_or_default().to_string(),
                assets,
            }
        })
        .collect()
}

pub fn asset_kind(name: &str) -> &'static str {
    let n = name.to_lowercase();
    const CHECKSUM: [&str; 6] = [".sha256", ".sha512", ".sig", ".asc", ".md5", ".txt"];
    if CHECKSUM.iter().any(|e| n.ends_with(e)) {
        return "checksum";
    }
    const INSTALLERS: [&str; 8] = [
        ".exe", ".msi", ".msix", ".dmg", ".pkg", ".deb", ".rpm", ".appimage",
    ];
    if INSTALLERS.iter().any(|e| n.ends_with(e)) {
        return "installer";
    }
    const ARCHIVES: [&str; 5] = [".zip", ".tar.gz", ".tgz", ".7z", ".tar.xz"];
    if ARCHIVES.iter().any(|e| n.ends_with(e)) {
        return "archive";
    }
    "other"
}

fn best_asset_index(assets: &[Asset]) -> Option<usize> {
    let mut best: Option<(i32, usize)> = None;
    for (i, a) in assets.iter().enumerate() {
        let n = a.name.to_lowercase();
        if a.kind == "checksum" {
            continue;
        }
        let mut score = 0;
        if n.contains("windows") || n.contains("win64") || n.contains("win32") {
            score += 5;
        }
        if n.contains("x64") || n.contains("amd64") || n.contains("x86_64") {
            score += 3;
        }
        if n.contains("arm64") || n.contains("aarch64") {
            score -= 3;
        }
        score += match a.kind.as_str() {
            "installer" => 4,
            "archive" => 1,
            _ => 0,
        };
        if n.ends_with(".exe") {
            score += 2;
        }
        if n.ends_with(".msi") {
            score += 3;
        }
        if best.map(|(s, _)| score > s).unwrap_or(true) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i)
}

fn detect_category(topics: &[String], desc: &str, name: &str) -> String {
    let hay = format!("{} {} {}", topics.join(" "), desc, name).to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| hay.contains(k));

    // 与 Komi Store 的 TopicCategory 关键词保持一致，命中顺序决定归属。
    if has(&[
        "privacy", "encryption", "vpn", "firewall", "password-manager", "pgp", "2fa",
        "e2ee", "security", "vulnerability", "secret", "malware", "sast", "pentest",
    ]) {
        "privacy"
    } else if has(&[
        "music-player", "video-player", "media", "podcast", "streaming", "audio", "video",
        "gallery", "player", "mpv", "vlc", "recorder",
    ]) {
        "media"
    } else if has(&[
        "productivity", "file-manager", "notes", "launcher", "calendar", "todo",
        "note-taking", "markdown", "writing", "kanban", "sprint", "jira",
        "project-management", "task-management",
    ]) {
        "productivity"
    } else if has(&[
        "proxy", "dns", "ad-blocker", "adblock", "torrent", "downloader", "network",
        "ssh", "wireguard", "socks5", "ftp", "p2p", "vpn",
    ]) {
        "networking"
    } else if has(&[
        "terminal", "developer-tools", "git-client", "editor", "cli", "ide", "devtools",
        "code-editor", "debugger", "api-client", "shell", "sdk", "linter", "formatter",
        "cicd", "continuous-integration", "devops", "github-actions", "pipeline",
        "monitoring", "observability", "llm", "agentic", "rag", "ollama",
    ]) {
        "devtools"
    } else {
        "other"
    }
    .to_string()
}

fn seed_search(text: &str, cat: Option<&str>, sort: &str, page: u32) -> SearchResult {
    let needle = text.to_lowercase();
    let mut items: Vec<AppCard> = seed::apps()
        .iter()
        .filter(|a| {
            cat.map(|c| a.category == c).unwrap_or(true)
                && (needle.is_empty()
                    || a.full_name.to_lowercase().contains(&needle)
                    || a.name.to_lowercase().contains(&needle)
                    || a.description_en.to_lowercase().contains(&needle)
                    || a.description_zh.as_deref().unwrap_or("").contains(&needle)
                    || a.topics.iter().any(|t| t.to_lowercase().contains(&needle)))
        })
        .cloned()
        .collect();

    // 内置快照没有覆盖该分类时退回全部快照，离线或限流时分类页不至于空白。
    if items.is_empty() && needle.is_empty() {
        items = seed::apps().iter().cloned().collect();
    }

    match sort {
        "updated" => items.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
        "name" => items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        _ => items.sort_by(|a, b| b.stars.cmp(&a.stars)),
    }

    let total = items.len() as u64;
    let per_page = 30usize;
    let start = ((page.max(1) as usize) - 1) * per_page;
    let items = items
        .into_iter()
        .skip(start)
        .take(per_page)
        .map(|mut a| {
            a.source = "seed".into();
            a
        })
        .collect();

    SearchResult {
        items,
        total,
        source: "seed".into(),
        notice: None,
        rate: RateInfo {
            remaining: -1,
            limit: 60,
            reset: 0,
            authenticated: false,
            via_proxy: false,
        },
    }
}

fn seed_counts() -> HashMap<String, u32> {
    let mut m = HashMap::new();
    for a in seed::apps() {
        *m.entry(a.category.clone()).or_insert(0) += 1;
    }
    m
}

fn validate_full_name(full_name: &str) -> Result<String, ApiError> {
    let parts: Vec<&str> = full_name.trim().split('/').collect();
    if parts.len() != 2
        || parts.iter().any(|p| {
            p.is_empty()
                || p.len() > 64
                || !p
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
        })
    {
        return Err(ApiError::new("bad_repo", "仓库名格式应为 owner/repo"));
    }
    Ok(format!("{}/{}", parts[0], parts[1]))
}

fn split_full_name(full_name: &str) -> Result<(String, String), ApiError> {
    let full = validate_full_name(full_name)?;
    let mut it = full.splitn(2, '/');
    let owner = it.next().unwrap_or("").to_string();
    let repo = it.next().unwrap_or("").to_string();
    Ok((owner, repo))
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        "download".into()
    } else {
        cleaned.chars().take(120).collect()
    }
}

fn url_host(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
        .unwrap_or_default()
}

fn pretty_name(raw: &str) -> String {
    if raw.chars().any(|c| c.is_uppercase()) {
        return raw.to_string();
    }
    let joined = raw
        .split(['-', '_', '.'])
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut chars = p.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    if joined.is_empty() {
        raw.to_string()
    } else {
        joined
    }
}

pub fn clean_description(s: &str) -> String {
    let s = s.trim();
    let mut out = String::new();
    let mut started = false;
    for ch in s.chars() {
        if !started {
            if ch.is_alphanumeric() || ch == '"' || ch == '\'' || ch == '(' {
                started = true;
                out.push(ch);
            }
            continue;
        }
        out.push(ch);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
