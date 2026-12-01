#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod github;
mod models;
mod seed;
mod state;
mod translate;

use models::{
    ApiError, CategoryCounts, InstalledApp, RepoDetail, SearchResult, Settings,
};
use state::AppState;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
async fn search_apps(
    state: State<'_, AppState>,
    query: Option<String>,
    category: Option<String>,
    sort: Option<String>,
    page: Option<u32>,
) -> Result<SearchResult, ApiError> {
    Ok(state
        .search(
            query.unwrap_or_default(),
            category,
            sort.unwrap_or_else(|| "recommended".into()),
            page.unwrap_or(1),
        )
        .await)
}

#[tauri::command]
async fn category_counts(
    state: State<'_, AppState>,
    query: Option<String>,
) -> Result<CategoryCounts, ApiError> {
    Ok(state.counts(query.unwrap_or_default()).await)
}

#[tauri::command]
async fn repo_detail(
    state: State<'_, AppState>,
    full_name: String,
) -> Result<RepoDetail, ApiError> {
    state.detail(&full_name).await
}

#[tauri::command]
async fn translate_batch(
    state: State<'_, AppState>,
    texts: Vec<String>,
    target: Option<String>,
) -> Result<Vec<Option<String>>, ApiError> {
    let target = target.unwrap_or_else(|| "zh".into());
    Ok(state.translate_batch(texts, &target).await)
}

#[tauri::command]
async fn install_asset(
    app: AppHandle,
    state: State<'_, AppState>,
    full_name: String,
    name: String,
    tag: String,
    asset_name: String,
    url: String,
    size: Option<u64>,
) -> Result<InstalledApp, ApiError> {
    state
        .download(
            &app,
            full_name,
            name,
            tag,
            asset_name,
            url,
            size.unwrap_or(0),
        )
        .await
}

#[tauri::command]
async fn installed_apps(state: State<'_, AppState>) -> Result<Vec<InstalledApp>, ApiError> {
    Ok(state.installed.lock().await.clone())
}

#[tauri::command]
async fn remove_installed(
    state: State<'_, AppState>,
    full_name: String,
    delete_file: Option<bool>,
) -> Result<Vec<InstalledApp>, ApiError> {
    let mut items = state.installed.lock().await;
    if let Some(pos) = items.iter().position(|i| i.full_name == full_name) {
        let record = items.remove(pos);
        if delete_file.unwrap_or(false) {
            let _ = std::fs::remove_file(&record.path);
        }
    }
    drop(items);
    let _ = state.save_installed().await;
    Ok(state.installed.lock().await.clone())
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<Settings, ApiError> {
    Ok(state.settings_snapshot().await)
}

#[tauri::command]
async fn save_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, ApiError> {
    state
        .save_settings(settings)
        .await
        .map_err(|e| ApiError::new("settings", e))
}

#[tauri::command]
async fn github_status(state: State<'_, AppState>) -> Result<serde_json::Value, ApiError> {
    let rate = state.rate.lock().await.clone();
    let settings = state.settings_snapshot().await;
    let has_token = state.effective_token().await.is_some();
    Ok(serde_json::json!({
        "rate": rate,
        "hasToken": has_token,
        "autoProxy": settings.auto_proxy,
        "downloadsDir": state.dirs.downloads.to_string_lossy(),
        "dataDir": state.dirs.root.to_string_lossy(),
    }))
}

#[tauri::command]
async fn open_path(path: String) -> Result<(), ApiError> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(ApiError::new("not_found", "路径不存在"));
    }
    let mut cmd = std::process::Command::new("explorer");
    if p.is_file() {
        // 安装记录里存的是文件路径，用 /select 打开所在目录并选中该文件
        cmd.arg(format!("/select,{}", p.display()));
    } else {
        cmd.arg(p);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| ApiError::new("open_failed", e.to_string()))
}

#[tauri::command]
async fn open_url(url: String) -> Result<(), ApiError> {
    if !url.starts_with("https://") {
        return Err(ApiError::new("bad_url", "只允许打开 https 链接"));
    }
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn()
        .map(|_| ())
        .map_err(|e| ApiError::new("open_failed", e.to_string()))
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let state = AppState::new(app.handle())
                .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            app.manage(state);

            // 在高 DPI（125% / 150%）的 Windows 上，配置里的 center 会按逻辑像素
            // 计算位置，导致窗口右侧超出屏幕。这里按显示器物理尺寸重新居中，
            // 并保证窗口不会大于可用工作区。
            if let Some(win) = app.get_webview_window("main") {
                // 窗口创建后 Tauri 还会按配置再定位一次，所以稍后再校正尺寸和位置。
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
                    if let Ok(Some(mon)) = win.current_monitor() {
                        let scale = mon.scale_factor();
                        let size = mon.size();
                        let work_w = size.width as f64;
                        let work_h = size.height as f64;
                        let want_w = (1400.0 * scale).min(work_w - 60.0);
                        let want_h = (880.0 * scale).min(work_h - 90.0);
                        let _ = win.set_size(tauri::PhysicalSize::new(
                            want_w.max(900.0) as u32,
                            want_h.max(600.0) as u32,
                        ));
                        let _ = win.set_position(tauri::PhysicalPosition::new(
                            ((work_w - want_w) / 2.0).max(0.0) as i32,
                            ((work_h - want_h) / 2.0).max(0.0) as i32,
                        ));
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            search_apps,
            category_counts,
            repo_detail,
            translate_batch,
            install_asset,
            installed_apps,
            remove_installed,
            get_settings,
            save_settings,
            github_status,
            open_path,
            open_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running application");
}
