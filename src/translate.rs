use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures_util::stream::{self, StreamExt};
use serde_json::{json, Value};
use tokio::sync::Semaphore;

use crate::github::clean_description;
use crate::models::Settings;
use crate::seed;
use crate::state::AppState;

/// 手工校订词典：内置快照中的英文简介 → 中文一句话介绍。
pub fn glossary() -> &'static HashMap<String, String> {
    static G: OnceLock<HashMap<String, String>> = OnceLock::new();
    G.get_or_init(|| {
        let mut m = HashMap::new();
        for app in seed::apps() {
            if let Some(zh) = &app.description_zh {
                m.insert(normalize(&app.description_en), zh.clone());
            }
        }
        m
    })
}

pub fn normalize(text: &str) -> String {
    let s = text.trim().to_lowercase();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    s.trim_end_matches(['.', '。', '!', '！', ' ']).to_string()
}

impl AppState {
    /// 批量翻译，返回与输入一一对应的结果；无法翻译时返回 None，由前端兜底。
    pub async fn translate_batch(&self, texts: Vec<String>, target: &str) -> Vec<Option<String>> {
        let n = texts.len();
        if target != "zh" {
            return texts.into_iter().map(Some).collect();
        }

        let settings = self.settings_snapshot().await;
        let mut out: Vec<Option<String>> = vec![None; n];
        let mut pending: Vec<(String, Vec<usize>)> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();

        {
            let cache = self.trans_cache.lock().await;
            for (i, raw) in texts.iter().enumerate() {
                let clean = trim_text(raw);
                if clean.is_empty() {
                    out[i] = Some(String::new());
                    continue;
                }
                let key = normalize(&clean);
                if let Some(zh) = glossary().get(&key) {
                    out[i] = Some(zh.clone());
                    continue;
                }
                if let Some(zh) = cache.get(&key) {
                    out[i] = Some(zh.clone());
                    continue;
                }
                if let Some(&slot) = index.get(&key) {
                    pending[slot].1.push(i);
                } else {
                    index.insert(key.clone(), pending.len());
                    pending.push((key, vec![i]));
                }
            }
        }

        if pending.is_empty() || settings.translate_provider == "off" {
            return out;
        }

        let jobs: Vec<(String, Vec<usize>)> = pending
            .into_iter()
            .map(|(key, idxs)| (trim_text(&key), idxs))
            .collect();

        let sem = Arc::new(Semaphore::new(6));
        let http = self.http.clone();
        let settings = settings.clone();

        let results: Vec<(String, Vec<usize>, Option<String>)> = stream::iter(jobs.into_iter().map(
            |(text, idxs)| {
                let sem = sem.clone();
                let http = http.clone();
                let settings = settings.clone();
                async move {
                    let _permit = sem.acquire().await.ok();
                    let zh = translate_one(&http, &settings, &text).await;
                    (normalize(&text), idxs, zh)
                }
            },
        ))
        .buffer_unordered(6)
        .collect()
        .await;

        let mut fresh: Vec<(String, String)> = Vec::new();
        for (key, idxs, zh) in results {
            if let Some(zh) = zh {
                for i in idxs {
                    out[i] = Some(zh.clone());
                }
                fresh.push((key, zh));
            }
        }

        if !fresh.is_empty() {
            let mut cache = self.trans_cache.lock().await;
            for (k, v) in fresh {
                cache.insert(k, v);
            }
            drop(cache);
            self.save_translations().await;
        }

        out
    }
}

fn trim_text(text: &str) -> String {
    let cleaned = clean_description(text);
    cleaned.chars().take(420).collect()
}

async fn translate_one(
    http: &reqwest::Client,
    settings: &Settings,
    text: &str,
) -> Option<String> {
    match settings.translate_provider.as_str() {
        "off" => None,
        "llm" => llm_translate(http, settings, text).await,
        "google" => match gtx_translate(http, text).await {
            Some(t) => Some(t),
            None => mymemory_translate(http, text).await,
        },
        _ => {
            if !settings.llm_key.trim().is_empty() {
                if let Some(t) = llm_translate(http, settings, text).await {
                    return Some(t);
                }
            }
            if let Some(t) = gtx_translate(http, text).await {
                return Some(t);
            }
            mymemory_translate(http, text).await
        }
    }
}

async fn llm_translate(
    http: &reqwest::Client,
    settings: &Settings,
    text: &str,
) -> Option<String> {
    let key = settings.llm_key.trim();
    if key.is_empty() {
        return None;
    }
    let base = settings.llm_base.trim_end_matches('/');
    let url = format!("{base}/chat/completions");
    let body = json!({
        "model": settings.llm_model,
        "temperature": 0.2,
        "max_tokens": 120,
        "messages": [
            {
                "role": "system",
                "content": "你是技术文案译者。把用户给出的 GitHub 项目简介翻译成一句简洁、自然、专业的中文，20~45 个字，保留产品名与专有名词，不要引号、不要解释、不要换行，只输出译文。"
            },
            { "role": "user", "content": text }
        ]
    });

    let resp = http
        .post(&url)
        .bearer_auth(key)
        .json(&body)
        .timeout(Duration::from_secs(25))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let v: Value = resp.json().await.ok()?;
    let content = v
        .get("choices")?
        .get(0)?
        .get("message")?
        .get("content")?
        .as_str()?;
    finalize(content)
}

async fn gtx_translate(http: &reqwest::Client, text: &str) -> Option<String> {
    let resp = http
        .get("https://translate.googleapis.com/translate_a/single")
        .query(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", "zh-CN"),
            ("dt", "t"),
            ("q", text),
        ])
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let v: Value = resp.json().await.ok()?;
    let segs = v.get(0)?.as_array()?;
    let mut out = String::new();
    for seg in segs {
        if let Some(s) = seg.get(0).and_then(|x| x.as_str()) {
            out.push_str(s);
        }
    }
    finalize(&out)
}

async fn mymemory_translate(http: &reqwest::Client, text: &str) -> Option<String> {
    let resp = http
        .get("https://api.mymemory.translated.net/get")
        .query(&[("q", text), ("langpair", "en|zh-CN")])
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let v: Value = resp.json().await.ok()?;
    let s = v
        .get("responseData")?
        .get("translatedText")?
        .as_str()?;
    finalize(s)
}

fn finalize(raw: &str) -> Option<String> {
    let s = raw
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '“' || c == '”' || c == '「' || c == '」')
        .trim();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        return None;
    }
    // 明显失败的原样返回、或超长内容，判为无效
    let zh_chars = s
        .chars()
        .filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c))
        .count();
    if zh_chars == 0 {
        return None;
    }
    Some(s.chars().take(160).collect())
}
