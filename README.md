# GitHub 应用市场

一个以 GitHub 为数据源的桌面应用市场，参考 [komi-store](https://github.com/komi-store/komi-store) 的界面风格，用 **Rust + Tauri v2** 实现。

![界面风格：三列卡片网格 + 分类侧栏 + 中文介绍](docs/preview.png)

## 功能

- **发现应用**：分类沿用 Komi Store 的 TopicCategory（隐私与安全 / 媒体 / 效率 / 网络 / 开发工具），也可直接搜索 GitHub 上的仓库；「全部应用」支持「加载更多」连续浏览（最多 300 条，自动去重）。
- **中英双语**：一键切换中文 / English。选择中文时，每个应用都会展示一句中文介绍。
- **应用详情**：星标、Fork、Issue、语言、许可证、更新时间、README 简介与仓库里的 Release 安装包。
- **一键下载**：从 Release 资产直接下载到本机「下载」目录，带实时进度条，可在「已安装」里查看与移除。
- **应对限流**：内置内存 + 磁盘缓存、请求镜像回退、精选种子数据，未登录也能稳定浏览。
- **浅色 / 深色主题**，全局 `Ctrl K` 聚焦搜索。

## 中文介绍是怎么来的

GitHub 仓库简介绝大多数只有英文。为了让中文模式下的每张卡片都有中文说明，项目采用多层回退：

1. **LLM 翻译**（可选，OpenAI 兼容接口，批量翻译并压缩长度）
2. **Google 翻译**（免费 gtx 接口）
3. **MyMemory** 翻译接口
4. **内置术语表 / 种子词典**（App Store 风格的人工译文）
5. **前端模板兜底**：`{应用名}：{分类}方向的开源工具。`

译文会落盘缓存（`%APPDATA%/app.ghmarket.desktop/translations.json`），避免重复请求。

翻译来源可在「设置 → 中文介绍来源」里选择 `自动 / 仅 LLM / 仅 Google / 关闭`，并配置 LLM 的 Base URL、模型名与 API Key。

## 运行

环境要求：Rust 1.77+、Windows 10/11（WebView2）、Node 不需要。

```bash
cargo run
```

首次启动会从 GitHub 实时拉取数据。若网络访问 `api.github.com` 受限，可在设置里保持「自动镜像加速」开启（直连失败时会回退到 `gh-proxy.com` 镜像；GitHub Token 永远不会发送给镜像）。

### 打包

```bash
cargo build --release
```

可执行文件位于 `target/release/gh-market.exe`。如需生成 NSIS 安装包，先安装 Tauri CLI 再执行打包（配置见 `tauri.conf.json` 的 `bundle` 段）：

```bash
cargo install tauri-cli
cargo tauri build
```

## 目录结构

```
src/
  main.rs        Tauri 命令注册、窗口定位、打开链接/目录
  github.rs      GitHub 搜索 / 详情 / Release、缓存、限流、镜像回退、首页分类聚合
  translate.rs   多级翻译管线与译文缓存
  models.rs      数据结构（AppCard / RepoDetail / Settings / 进度事件等）
  seed.rs        16 个精选应用的中文种子数据（离线与限流兜底）
  state.rs       应用状态、设置与缓存目录
  seed.json      种子数据
ui/
  index.html     页面结构（侧栏、搜索、卡片网格、详情/设置/已安装弹窗）
  styles.css     GitHub 风格浅色 / 深色主题与响应式布局
  app.js         状态管理、数据加载、翻译、下载进度、交互逻辑
  i18n.js        中英文案
  icons.js       内联 SVG 图标
capabilities/    Tauri 窗口权限配置
tools/           维护脚本（抓取种子数据、生成图标）
```

## 说明

- 本项目是**非官方**客户端，与 GitHub 无关联；应用数据与下载均直接来自 GitHub。
- 下载只允许 `https` 且域名限定在 `github.com`、`api.github.com`、`*.githubusercontent.com`、`*.githubassets.com`。
- 无 Token 时 GitHub 搜索接口限流较严（约 10 次/分钟），应用会自动使用缓存与种子数据；在设置里填入个人 Token 可显著提高配额。
