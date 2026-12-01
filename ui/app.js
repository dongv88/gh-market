/* GitHub 应用市场 · 前端逻辑（原生 JS，无构建步骤） */
(function () {
  'use strict';

  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
  const Icons = window.Icons;
  const DICT = window.I18N;
  const TAURI = window.__TAURI__;

  const invoke = (cmd, args) => {
    if (!TAURI || !TAURI.core) {
      return Promise.reject({ code: 'no_tauri', message: '请通过 Tauri 桌面应用运行。' });
    }
    return TAURI.core.invoke(cmd, args || {});
  };

  // 分类沿用 Komi Store 的 TopicCategory
  const CATS = ['privacy', 'media', 'productivity', 'networking', 'devtools'];
  const CAT_KEY = {
    privacy: 'catPrivacy',
    media: 'catMedia',
    productivity: 'catProductivity',
    networking: 'catNetworking',
    devtools: 'catDevtools',
    other: 'catOther'
  };
  const SORTS = [
    { key: 'recommended', label: 'sortRecommended' },
    { key: 'stars', label: 'sortStars' },
    { key: 'updated', label: 'sortUpdated' },
    { key: 'name', label: 'sortName' }
  ];

  const state = {
    locale: 'zh',
    theme: 'light',
    view: 'all',
    query: '',
    sort: 'recommended',
    page: 1,
    cards: [],
    total: 0,
    source: 'live',
    notice: null,
    rate: null,
    counts: {},
    installed: [],
    settings: null,
    status: null,
    loading: false,
    error: null,
    reqSeq: 0,
    zhMap: Object.create(null),
    pendingZh: new Set(),
    detail: null,
    detailFull: null,
    detailError: null,
    progress: Object.create(null)
  };

  /* ------------------------------------------------------------ 工具函数 */

  function t(key, vars) {
    const dict = DICT[state.locale] || DICT.zh;
    let s = dict[key];
    if (s == null) s = (DICT.zh && DICT.zh[key]) || key;
    if (vars) {
      Object.keys(vars).forEach((k) => {
        s = s.split('{' + k + '}').join(String(vars[k]));
      });
    }
    return s;
  }

  function esc(v) {
    return String(v == null ? '' : v)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function fmtNum(n) {
    const v = Number(n) || 0;
    try {
      return new Intl.NumberFormat(state.locale === 'zh' ? 'zh-CN' : 'en-US').format(v);
    } catch (e) {
      return String(v);
    }
  }

  function fmtCompact(n) {
    const v = Number(n) || 0;
    try {
      return new Intl.NumberFormat(state.locale === 'zh' ? 'zh-CN' : 'en-US', {
        notation: 'compact',
        maximumFractionDigits: 1
      }).format(v);
    } catch (e) {
      return v >= 1000 ? (v / 1000).toFixed(1) + 'k' : String(v);
    }
  }

  function fmtBytes(n) {
    const v = Number(n) || 0;
    if (v <= 0) return '—';
    const units = ['B', 'KB', 'MB', 'GB'];
    let i = 0;
    let x = v;
    while (x >= 1024 && i < units.length - 1) {
      x /= 1024;
      i += 1;
    }
    return (i === 0 ? x.toFixed(0) : x.toFixed(x >= 100 ? 0 : 1)) + ' ' + units[i];
  }

  function formatDate(iso) {
    if (!iso) return '—';
    const d = new Date(iso);
    if (isNaN(d.getTime())) return String(iso).slice(0, 10);
    try {
      return new Intl.DateTimeFormat(state.locale === 'zh' ? 'zh-CN' : 'en-US', {
        year: 'numeric',
        month: 'short',
        day: 'numeric'
      }).format(d);
    } catch (e) {
      return d.toISOString().slice(0, 10);
    }
  }

  function catLabel(cat) {
    return t(CAT_KEY[cat] || 'catOther');
  }

  function msgOf(e) {
    if (!e) return 'unknown';
    if (typeof e === 'string') return e;
    if (e.message) return e.message;
    try {
      return JSON.stringify(e);
    } catch (err) {
      return String(e);
    }
  }

  function sanitizeName(name) {
    let out = Array.from(String(name))
      .map((ch) => (/[A-Za-z0-9.\-_+ ]/.test(ch) ? ch : '_'))
      .join('');
    out = out.trim().replace(/^\.+/, '').replace(/\.+$/, '');
    return (out || 'download').slice(0, 120);
  }

  function debounce(fn, ms) {
    let timer = 0;
    return function () {
      const args = arguments;
      clearTimeout(timer);
      timer = setTimeout(() => fn.apply(null, args), ms);
    };
  }

  function installedByFull(full) {
    return state.installed.find((i) => i.full_name.toLowerCase() === String(full).toLowerCase());
  }

  function progressKey(full, assetName) {
    return full + '|' + sanitizeName(assetName);
  }

  function toast(text, kind) {
    const box = document.createElement('div');
    box.className = 'toast ' + (kind || '');
    box.textContent = text;
    $('#toasts').appendChild(box);
    setTimeout(() => {
      box.style.transition = 'opacity .25s ease, transform .25s ease';
      box.style.opacity = '0';
      box.style.transform = 'translateY(6px)';
      setTimeout(() => box.remove(), 260);
    }, kind === 'err' ? 5200 : 3200);
  }

  /* ------------------------------------------------------------ 主题 / 语言 */

  function applyTheme() {
    document.documentElement.dataset.theme = state.theme;
    $('#themeIcon').innerHTML = state.theme === 'dark' ? Icons.sun(15) : Icons.moon(15);
    $('#themeLabel').textContent = t(state.theme === 'dark' ? 'themeLight' : 'themeDark');
  }

  function applyStaticI18n() {
    document.documentElement.lang = state.locale === 'zh' ? 'zh-CN' : 'en';
    document.title = t('appTitle');
    $$('[data-i18n]').forEach((el) => {
      el.textContent = t(el.dataset.i18n);
    });
    $$('[data-i18n-ph]').forEach((el) => {
      el.placeholder = t(el.dataset.i18nPh);
    });
    $('#brandMarket').textContent = t('brandMarket');
    $('#langLabel').textContent = t('langSwitch');
    $('#sortLabel').textContent = t(SORTS.find((s) => s.key === state.sort).label);
    $('#searchInput').placeholder = t('searchPlaceholder');
    applyTheme();
    renderStatus();
  }

  function persistSettings(patch) {
    const base = Object.assign({}, state.settings || {});
    state.settings = Object.assign(base, patch);
    const payload = {
      locale: state.settings.locale || state.locale,
      theme: state.settings.theme || state.theme,
      token: state.settings.token || '',
      auto_proxy: !!state.settings.auto_proxy,
      translate_provider: state.settings.translate_provider || 'auto',
      llm_base: state.settings.llm_base || '',
      llm_model: state.settings.llm_model || '',
      llm_key: state.settings.llm_key || ''
    };
    invoke('save_settings', { settings: payload }).catch((e) =>
      toast(msgOf(e), 'err')
    );
  }

  function setLocale(locale) {
    state.locale = locale === 'en' ? 'en' : 'zh';
    persistSettings({ locale: state.locale });
    applyStaticI18n();
    renderAll();
    if (state.locale === 'zh') {
      ensureTranslations(state.cards);
      ensureDetailTranslation();
    }
    if (!$('#detailBackdrop').hidden && state.detail) renderDetail();
  }

  function toggleTheme() {
    state.theme = state.theme === 'dark' ? 'light' : 'dark';
    persistSettings({ theme: state.theme });
    applyTheme();
  }

  /* ------------------------------------------------------------ 侧边栏 / 状态 */

  function navItem({ key, label, count, icon, view }) {
    const active = view === state.view;
    return (
      '<button class="nav-item' +
      (active ? ' active' : '') +
      '" data-view="' +
      esc(view) +
      '" data-nav-key="' +
      esc(key) +
      '" role="tab" aria-selected="' +
      (active ? 'true' : 'false') +
      '">' +
      '<span class="tile" data-cat="' +
      esc(icon) +
      '">' +
      Icons.tile(icon, 17) +
      '</span>' +
      '<span class="nav-label">' +
      esc(label) +
      '</span>' +
      '<span class="nav-count">' +
      (count == null ? '' : esc(count)) +
      '</span>' +
      '</button>'
    );
  }

  function renderSidebar() {
    const allCount = CATS.reduce((sum, c) => sum + (Number(state.counts[c]) || 0), 0);
    let html = navItem({
      key: 'all',
      label: t('all'),
      count: allCount || null,
      icon: 'all',
      view: 'all'
    });
    CATS.forEach((cat) => {
      html += navItem({
        key: cat,
        label: catLabel(cat),
        count: state.counts[cat] == null ? null : state.counts[cat],
        icon: cat,
        view: cat
      });
    });
    $('#navDiscover').innerHTML = html;

    $('#navMine').innerHTML =
      '<button class="nav-item" data-view="installed" data-nav-key="installed">' +
      '<span class="tile" data-cat="installed">' +
      Icons.tile('installed', 17) +
      '</span>' +
      '<span class="nav-label">' +
      esc(t('installed')) +
      '</span>' +
      '<span class="nav-count">' +
      (state.installed.length || '') +
      '</span>' +
      '</button>';
  }

  function renderStatus() {
    const dot = $('#statusDot');
    if (!dot) return;
    const rate = state.rate;
    const authed = (state.status && state.status.hasToken) || (rate && rate.authenticated);
    let cls = '';
    let label = t('statusConnecting');
    if (state.notice === 'offline') {
      cls = 'bad';
      label = t('statusOffline');
    } else if (state.notice === 'rate_limited' || (rate && rate.limit > 0 && rate.remaining === 0)) {
      cls = 'warn';
      label = t('statusLimited');
    } else if (rate && authed) {
      cls = 'ok';
      label = t('statusAuthed');
    } else if (rate && (rate.remaining !== 0 || rate.limit === 0)) {
      cls = 'ok';
      label = t('statusConnected');
    }
    dot.className = 'status-dot ' + cls;
    dot.title = label;
    $('#statusText').textContent = label;
  }

  /* ------------------------------------------------------------ 头部 / 通知 */

  function renderHead() {
    const titleEl = $('#pageTitle');
    if (titleEl) {
      titleEl.textContent = state.query
        ? t('searchResultFor', { q: state.query })
        : state.view !== 'all'
          ? catLabel(state.view)
          : t('title');
    }
    const count = $('#resultCount');
    if (state.loading && !state.cards.length) {
      count.textContent = t('searching');
    } else if (state.error && !state.cards.length) {
      count.textContent = '—';
    } else {
      count.textContent = t('count', { n: fmtNum(state.total || state.cards.length) });
    }

    const chip = $('#headSource');
    const showChip = state.source === 'seed' || !!state.notice;
    chip.hidden = !showChip;
    if (showChip) {
      chip.textContent = t(
        state.source === 'seed' ? 'sourceSeed' : state.source === 'cache' ? 'sourceCache' : 'sourceLive'
      );
    }
  }

  function renderNotice() {
    const el = $('#notice');
    if (!state.notice) {
      el.hidden = true;
      el.innerHTML = '';
      return;
    }
    const key =
      state.notice === 'rate_limited'
        ? 'noticeRate'
        : state.notice === 'offline'
          ? 'noticeOffline'
          : 'noticeCache';
    const src = t(
      state.source === 'seed' ? 'sourceSeed' : state.source === 'cache' ? 'sourceCache' : 'sourceLive'
    );
    let html = '<span>' + esc(t(key, { source: src })) + '</span>';
    if (state.notice === 'rate_limited') {
      html += '<button type="button" data-settings-open>' + esc(t('configure')) + '</button>';
    }
    el.innerHTML = html;
    el.hidden = false;
  }

  /* ------------------------------------------------------------ 卡片 */

  function descFor(card) {
    if (state.locale === 'en') {
      return card.description_en || t('untitled');
    }
    const zh = card.description_zh || state.zhMap[card.full_name];
    if (zh) return zh;
    // 翻译进行中先展示英文原文，避免出现生硬的模板句式
    if (state.pendingZh.has(card.full_name) && card.description_en) {
      return card.description_en;
    }
    return t('fallbackDesc', { name: card.name, category: catLabel(card.category) });
  }

  function descPending(card) {
    return (
      state.locale === 'zh' &&
      !card.description_zh &&
      !state.zhMap[card.full_name] &&
      state.pendingZh.has(card.full_name)
    );
  }

  function cardHtml(card) {
    const inst = installedByFull(card.full_name);
    const pricing = card.pricing === 'paid' ? 'paid' : 'free';
    return (
      '<article class="card" tabindex="0" data-full="' +
      esc(card.full_name) +
      '" aria-label="' +
      esc(card.name) +
      '">' +
      '<div class="card-head">' +
      '<span class="tile" data-cat="' +
      esc(card.category || 'other') +
      '">' +
      Icons.tile(card.category || 'other', 22) +
      '</span>' +
      '<div class="card-title-wrap">' +
      '<div class="card-title-row">' +
      '<h3 class="card-title">' +
      esc(card.name) +
      '</h3>' +
      '<span class="badge ' +
      pricing +
      '">' +
      esc(t(pricing)) +
      '</span>' +
      '</div>' +
      '<div class="card-owner">by ' +
      esc(card.owner) +
      '</div>' +
      '</div>' +
      '</div>' +
      '<p class="card-desc' +
      (descPending(card) ? ' placeholder' : '') +
      '">' +
      esc(descFor(card)) +
      '</p>' +
      '<div class="card-foot">' +
      '<span class="stat" title="' +
      esc(t('stars')) +
      '">' +
      Icons.star(13) +
      '<b>' +
      esc(fmtCompact(card.stars)) +
      '</b></span>' +
      '<span class="stat" title="' +
      esc(t('forks')) +
      '">' +
      Icons.fork(13) +
      '<b>' +
      esc(fmtCompact(card.forks)) +
      '</b></span>' +
      '<button type="button" class="btn ' +
      (inst ? 'installed' : '') +
      '" data-card-action="' +
      (inst ? 'folder' : 'detail') +
      '" data-full="' +
      esc(card.full_name) +
      '"' +
      (inst ? ' data-path="' + esc(inst.path) + '"' : '') +
      '>' +
      esc(inst ? t('installedBtn') : t('get')) +
      '</button>' +
      '</div>' +
      '</article>'
    );
  }

  function skeletonHtml(n) {
    let html = '';
    for (let i = 0; i < n; i += 1) {
      html +=
        '<div class="skeleton-card">' +
        '<div class="sk-row"><div class="sk sk-tile"></div><div style="flex:1"><div class="sk sk-line w60"></div><div class="sk sk-line w40" style="margin-top:8px"></div></div></div>' +
        '<div class="sk sk-line w90"></div>' +
        '<div class="sk sk-line w60"></div>' +
        '<div class="sk-row" style="margin-top:auto"><div class="sk sk-line" style="width:56px"></div><div class="sk sk-line" style="width:48px"></div></div>' +
        '</div>';
    }
    return html;
  }

  function renderGrid() {
    const grid = $('#grid');
    if (state.loading && !state.cards.length) {
      grid.innerHTML = skeletonHtml(6);
      return;
    }
    if (state.error && !state.cards.length) {
      grid.innerHTML =
        '<div class="empty"><b>' +
        esc(t('loadFailed')) +
        '</b><p>' +
        esc(state.error) +
        '</p><button type="button" class="btn" data-retry>' +
        esc(t('retry')) +
        '</button></div>';
      return;
    }
    if (!state.cards.length) {
      grid.innerHTML =
        '<div class="empty"><b>' +
        esc(t('noResults')) +
        '</b><p>' +
        esc(t('noResultsHint')) +
        '</p><button type="button" class="btn" data-clear>' +
        esc(t('clearFilter')) +
        '</button></div>';
      return;
    }
    grid.innerHTML = state.cards.map(cardHtml).join('');
  }

  function renderPager() {
    const pager = $('#pager');
    // 全部应用首页来自分类聚合（total 只有聚合条数），翻页后会走通用搜索，
    // 所以这里对“全部应用”额外放行，最多加载 300 条。
    const browsingAll = state.view === 'all' && !state.query;
    const canMore =
      !state.loading &&
      state.cards.length > 0 &&
      (state.cards.length < state.total || browsingAll) &&
      state.cards.length < 300;
    pager.hidden = !canMore;
    if (canMore) {
      pager.innerHTML =
        '<button type="button" class="btn" data-more>' + esc(t('loadMore')) + '</button>';
    } else {
      pager.innerHTML = '';
    }
  }

  function renderAll() {
    renderSidebar();
    renderHead();
    renderNotice();
    renderGrid();
    renderPager();
    renderStatus();
  }

  /* 首页浏览结果本身就是按分类抓取的，用实际展示数量作为侧边栏计数更准确 */
  function recountFromCards() {
    const counts = Object.create(null);
    CATS.forEach((c) => {
      counts[c] = 0;
    });
    state.cards.forEach((c) => {
      if (counts[c.category] != null) counts[c.category] += 1;
    });
    state.counts = counts;
  }

  /* ------------------------------------------------------------ 数据加载 */

  async function load(reset) {
    const seq = ++state.reqSeq;
    if (reset) {
      state.page = 1;
      state.cards = [];
      state.total = 0;
      state.error = null;
      state.loading = true;
      renderHead();
      renderGrid();
      renderPager();
    } else {
      state.loading = true;
      renderPager();
    }

    try {
      const res = await invoke('search_apps', {
        query: state.query,
        category: state.view === 'all' ? null : state.view,
        sort: state.sort,
        page: state.page
      });
      if (seq !== state.reqSeq) return;
      state.loading = false;
      state.source = res.source || 'live';
      state.notice = res.notice || null;
      state.rate = res.rate || state.rate;
      state.total = res.total || 0;
      const items = res.items || [];
      const base = reset ? [] : state.cards;
      const seen = new Set(base.map((c) => c.full_name));
      // 首页是分类聚合结果，翻页走通用搜索，可能与已有卡片重复，这里按仓库去重
      const fresh = items.filter((c) => c && c.full_name && !seen.has(c.full_name) && seen.add(c.full_name));
      state.cards = base.concat(fresh);
      state.error = null;
      if (reset && state.view === 'all' && !state.query) recountFromCards();
      renderAll();
      ensureTranslations(state.cards);
    } catch (e) {
      if (seq !== state.reqSeq) return;
      state.loading = false;
      state.error = msgOf(e);
      renderAll();
    }
  }

  async function refreshStatus() {
    try {
      const s = await invoke('github_status');
      state.status = s;
      if (s && s.rate) state.rate = s.rate;
      renderStatus();
    } catch (e) {
      /* ignore */
    }
  }

  async function loadInstalled() {
    try {
      state.installed = (await invoke('installed_apps')) || [];
      renderSidebar();
      renderGrid();
      if (state.detail) renderDetail();
    } catch (e) {
      /* ignore */
    }
  }

  /* ------------------------------------------------------------ 翻译 */

  function ensureTranslations(cards) {
    if (state.locale !== 'zh' || !cards || !cards.length) return;
    const need = [];
    const seen = new Set();
    cards.forEach((c) => {
      if (
        !c ||
        !c.description_en ||
        c.description_zh ||
        state.zhMap[c.full_name] ||
        state.pendingZh.has(c.full_name) ||
        seen.has(c.full_name)
      ) {
        return;
      }
      seen.add(c.full_name);
      need.push(c);
    });
    if (!need.length) return;

    need.forEach((c) => state.pendingZh.add(c.full_name));
    invoke('translate_batch', {
      texts: need.map((c) => c.description_en),
      target: 'zh'
    })
      .then((list) => {
        let changed = false;
        need.forEach((c, i) => {
          state.pendingZh.delete(c.full_name);
          const zh = list ? list[i] : null;
          if (zh) {
            state.zhMap[c.full_name] = zh;
            changed = true;
          }
        });
        if (state.locale === 'zh') renderGrid();
        if (changed && state.detail && !state.detail.description_zh && state.zhMap[state.detail.full_name]) {
          renderDetail();
        }
      })
      .catch(() => {
        need.forEach((c) => state.pendingZh.delete(c.full_name));
      });
  }

  function ensureDetailTranslation() {
    const d = state.detail;
    if (!d || state.locale !== 'zh' || !d.description_en) return;
    if (d.description_zh || state.zhMap[d.full_name] || state.pendingZh.has(d.full_name)) return;
    const full = d.full_name;
    state.pendingZh.add(full);
    invoke('translate_batch', { texts: [d.description_en], target: 'zh' })
      .then((list) => {
        state.pendingZh.delete(full);
        const zh = list ? list[0] : null;
        if (zh) state.zhMap[full] = zh;
        if (state.detail && state.detail.full_name === full) renderDetail();
      })
      .catch(() => state.pendingZh.delete(full));
  }

  /* ------------------------------------------------------------ 详情 */

  function detailSkeleton() {
    return (
      '<div class="modal-head detail-bar"><span class="detail-crumb">GitHub · Marketplace</span>' +
      '<button class="icon-btn" data-close="detail" aria-label="' +
      esc(t('close')) +
      '">' +
      Icons.close(16) +
      '</button></div>' +
      '<div class="modal-body"><div class="detail-loading">' +
      '<div class="sk sk-line w60"></div>' +
      '<div class="sk sk-line w90"></div>' +
      '<div class="sk sk-line w40"></div>' +
      '<div class="sk" style="height:80px;border-radius:10px;margin-top:8px"></div>' +
      '<div class="sk" style="height:120px;border-radius:10px"></div>' +
      '</div></div>'
    );
  }

  function openDetail(full) {
    state.detailFull = full;
    state.detail = null;
    state.detailError = null;
    $('#detailBackdrop').hidden = false;
    $('#detailModal').innerHTML = detailSkeleton();

    invoke('repo_detail', { fullName: full })
      .then((d) => {
        if (state.detailFull !== full) return;
        state.detail = d;
        state.detailError = null;
        renderDetail();
        ensureDetailTranslation();
      })
      .catch((e) => {
        if (state.detailFull !== full) return;
        state.detailError = msgOf(e);
        renderDetail();
      });
  }

  function closeDetail() {
    $('#detailBackdrop').hidden = true;
    state.detail = null;
    state.detailFull = null;
    state.detailError = null;
  }

  function assetRow(d, rel, a) {
    const inst = installedByFull(d.full_name);
    const sanitized = sanitizeName(a.name);
    const key = progressKey(d.full_name, a.name);
    const prog = state.progress[key];
    const isInst = inst && sanitizeName(inst.asset) === sanitized && (!inst.tag || inst.tag === rel.tag);

    let right;
    if (prog && !prog.done && !prog.error) {
      const pct = prog.total ? Math.min(100, Math.floor((prog.received * 100) / prog.total)) : 0;
      right =
        '<div class="dl" data-dl-key="' +
        esc(key) +
        '"><div class="dl-bar"><i style="width:' +
        pct +
        '%"></i></div><span class="dl-pct">' +
        pct +
        '%</span></div>';
    } else if (isInst) {
      right =
        '<button type="button" class="btn btn-sm installed" data-folder="' +
        esc(inst.path) +
        '">' +
        esc(t('installedBtn')) +
        '</button>';
    } else {
      right =
        '<button type="button" class="btn btn-sm" data-install-full="' +
        esc(d.full_name) +
        '" data-install-tag="' +
        esc(rel.tag) +
        '" data-install-name="' +
        esc(a.name) +
        '">' +
        esc(t('install')) +
        '</button>';
    }

    const sub =
      fmtBytes(a.size) +
      (a.download_count ? ' · ' + esc(t('downloadsCount', { n: fmtNum(a.download_count) })) : '');

    return (
      '<div class="asset">' +
      '<span class="asset-icon">' +
      Icons.package(15) +
      '</span>' +
      '<div class="asset-meta">' +
      '<div class="asset-name" title="' +
      esc(a.name) +
      '">' +
      esc(a.name) +
      (a.recommended ? '<span class="rec">' + esc(t('recommended')) + '</span>' : '') +
      '</div>' +
      '<div class="asset-sub">' +
      sub +
      '</div>' +
      '</div>' +
      right +
      '</div>'
    );
  }

  function releaseHtml(d, rel, idx) {
    const assets = (rel.assets || [])
      .filter((a) => a.kind !== 'checksum')
      .sort((a, b) => {
        if (a.recommended !== b.recommended) return a.recommended ? -1 : 1;
        const order = { installer: 0, archive: 1, other: 2, checksum: 3 };
        const oa = order[a.kind] == null ? 9 : order[a.kind];
        const ob = order[b.kind] == null ? 9 : order[b.kind];
        return oa - ob;
      });

    const body = assets.length
      ? '<div class="assets">' + assets.map((a) => assetRow(d, rel, a)).join('') + '</div>'
      : '<div class="assets"><div class="detail-empty">' + esc(t('noAssets')) + '</div></div>';

    return (
      '<div class="release">' +
      '<div class="release-head">' +
      '<span class="release-tag">' +
      esc(rel.tag || 'release') +
      '</span>' +
      (idx === 0 && !rel.prerelease ? '<span class="latest">' + esc(t('latest')) + '</span>' : '') +
      (rel.prerelease ? '<span class="latest" style="background:transparent;color:var(--muted);border-color:var(--border)">' + esc(t('prerelease')) + '</span>' : '') +
      '<span>' +
      esc(formatDate(rel.published_at)) +
      '</span>' +
      '<button type="button" class="release-link" data-open-url="' +
      esc(rel.url) +
      '">' +
      esc(t('viewGithub')) +
      Icons.externalSmall(11) +
      '</button>' +
      '</div>' +
      body +
      '</div>'
    );
  }

  function renderDetail() {
    const el = $('#detailModal');
    if (!state.detail) {
      if (state.detailError) {
        el.innerHTML =
          '<div class="modal-head detail-bar"><span class="detail-crumb">GitHub · Marketplace</span>' +
          '<button class="icon-btn" data-close="detail" aria-label="' +
          esc(t('close')) +
          '">' +
          Icons.close(16) +
          '</button></div>' +
          '<div class="modal-body"><div class="detail-empty">' +
          esc(state.detailError) +
          '</div><div style="text-align:center;margin-top:12px"><button type="button" class="btn" data-retry-detail="' +
          esc(state.detailFull || '') +
          '">' +
          esc(t('retry')) +
          '</button></div></div>';
      } else {
        el.innerHTML = detailSkeleton();
      }
      return;
    }

    const d = state.detail;
    const cat = d.category || 'other';
    const inst = installedByFull(d.full_name);
    const zhActive = state.locale === 'zh';
    const translated = d.description_zh || state.zhMap[d.full_name];
    const descPendingZh = zhActive && !translated && state.pendingZh.has(d.full_name);
    const descText = zhActive
      ? translated ||
        (descPendingZh && d.description_en
          ? d.description_en
          : t('fallbackDesc', { name: d.name, category: catLabel(cat) }))
      : d.description_en || t('untitled');
    const original =
      zhActive && translated && d.description_en
        ? '<p class="original-desc"><b>' +
          esc(t('originalDesc')) +
          ' · </b>' +
          esc(d.description_en) +
          '</p>'
        : '';

    const topics = (d.topics || []).slice(0, 8);
    const meta = [];
    if (d.language) meta.push(t('language') + ' · ' + esc(d.language));
    if (d.license) meta.push(t('license') + ' · ' + esc(d.license));
    if (d.updated_at) meta.push(t('updatedAt', { t: esc(formatDate(d.updated_at)) }));
    if (d.archived) meta.push('Archived');

    let releaseSection;
    if (d.releases && d.releases.length) {
      releaseSection = d.releases.map((r, i) => releaseHtml(d, r, i)).join('');
    } else {
      releaseSection =
        '<div class="detail-empty">' +
        esc(d.notice === 'rate_limited' ? t('releasesUnavailable') : t('noReleases')) +
        '</div>';
    }

    const noticeBanner =
      d.notice === 'rate_limited'
        ? '<div class="notice" style="margin:0 0 16px">' +
          esc(t('noticeRate', { source: t('sourceLive') })) +
          '<button type="button" data-settings-open>' +
          esc(t('configure')) +
          '</button></div>'
        : '';

    el.innerHTML =
      '<div class="modal-head detail-bar"><span class="detail-crumb">' +
      esc(d.full_name) +
      '</span>' +
      '<button class="icon-btn" data-close="detail" aria-label="' +
      esc(t('close')) +
      '">' +
      Icons.close(16) +
      '</button></div>' +
      '<div class="modal-body">' +
      noticeBanner +
      '<div class="detail-hero">' +
      '<span class="tile" data-cat="' +
      esc(cat) +
      '">' +
      Icons.tile(cat, 28) +
      '</span>' +
      '<div class="detail-hero-main">' +
      '<h2>' +
      esc(d.name) +
      '<span class="badge ' +
      (d.pricing === 'paid' ? 'paid' : 'free') +
      '">' +
      esc(t(d.pricing === 'paid' ? 'paid' : 'free')) +
      '</span></h2>' +
      '<div class="detail-owner">' +
      esc(d.owner) +
      ' · ' +
      esc(catLabel(cat)) +
      '</div>' +
      '</div>' +
      '<div class="detail-hero-actions">' +
      (inst
        ? '<button type="button" class="btn" data-folder="' +
          esc(inst.path) +
          '">' +
          Icons.folder(15) +
          esc(t('openFolder')) +
          '</button>'
        : '') +
      '<button type="button" class="btn btn-ghost" data-open-url="' +
      esc(d.html_url || 'https://github.com/' + d.full_name) +
      '">' +
      Icons.github(14) +
      esc(t('viewGithub')) +
      '</button>' +
      '</div>' +
      '</div>' +
      '<div class="detail-stats">' +
      '<div class="stat-box"><i>' +
      esc(t('stars')) +
      '</i><b>' +
      esc(fmtNum(d.stars)) +
      '</b></div>' +
      '<div class="stat-box"><i>' +
      esc(t('forks')) +
      '</i><b>' +
      esc(fmtNum(d.forks)) +
      '</b></div>' +
      '<div class="stat-box"><i>' +
      esc(t('issues')) +
      '</i><b>' +
      esc(fmtNum(d.open_issues)) +
      '</b></div>' +
      '</div>' +
      (meta.length ? '<div class="meta-line" style="margin-top:12px">' + meta.map((m) => '<span>' + m + '</span>').join('') + '</div>' : '') +
      '<div class="detail-section"><div class="section-label">' +
      esc(t('detailAbout')) +
      (zhActive ? '<span class="count-chip">' + esc(t('translation')) + '</span>' : '') +
      '</div><p class="detail-desc" id="detailDesc">' +
      esc(descText) +
      '</p>' +
      original +
      '</div>' +
      (topics.length
        ? '<div class="detail-section"><div class="section-label">' +
          esc(t('topics')) +
          '</div><div class="chips">' +
          topics.map((x) => '<span class="chip">' + esc(x) + '</span>').join('') +
          '</div></div>'
        : '') +
      '<div class="detail-section"><div class="section-label">' +
      esc(t('releases')) +
      '<span class="count-chip">' +
      (d.releases ? d.releases.length : 0) +
      '</span></div>' +
      releaseSection +
      '</div>' +
      '</div>';
  }

  /* ------------------------------------------------------------ 下载 */

  async function startInstall(full, tag, assetName) {
    const d = state.detail;
    if (!d || !d.releases) return;
    const rel = d.releases.find((r) => r.tag === tag) || d.releases.find((r) => (r.assets || []).some((a) => a.name === assetName));
    if (!rel) return;
    const asset = (rel.assets || []).find((a) => a.name === assetName);
    if (!asset) return;

    const key = progressKey(full, asset.name);
    state.progress[key] = {
      full_name: full,
      asset: asset.name,
      received: 0,
      total: asset.size || 0,
      done: false,
      error: null
    };
    renderDetail();

    try {
      await invoke('install_asset', {
        fullName: full,
        name: d.name,
        tag: rel.tag,
        assetName: asset.name,
        url: asset.url,
        size: asset.size || 0
      });
      delete state.progress[key];
      await loadInstalled();
      if (state.detail && state.detail.full_name === full) renderDetail();
      renderGrid();
      toast(t('installedToast'), 'ok');
    } catch (e) {
      delete state.progress[key];
      if (state.detail && state.detail.full_name === full) renderDetail();
      toast(t('downloadFailed', { msg: msgOf(e) }), 'err');
    }
  }

  function onProgress(p) {
    if (!p || !p.full_name) return;
    const key = progressKey(p.full_name, p.asset);
    state.progress[key] = p;

    $$('#detailModal [data-dl-key]').forEach((holder) => {
      const parts = holder.dataset.dlKey.split('|');
      const full = parts[0];
      const asset = parts.slice(1).join('|');
      if (full !== p.full_name || sanitizeName(asset) !== p.asset) return;
      const pct = p.total ? Math.min(100, Math.floor((p.received * 100) / p.total)) : 0;
      const bar = holder.querySelector('i');
      const lbl = holder.querySelector('.dl-pct');
      if (bar) bar.style.width = (p.done ? 100 : pct) + '%';
      if (lbl) lbl.textContent = (p.done ? 100 : pct) + '%';
    });

    if (p.error) {
      toast(t('downloadFailed', { msg: p.error }), 'err');
    }
  }

  /* ------------------------------------------------------------ 设置 */

  function openSettings() {
    const s = state.settings || {};
    $('#setToken').value = s.token || '';
    $('#setProxy').checked = s.auto_proxy !== false;
    $('#setProvider').value = s.translate_provider || 'auto';
    $('#setLlmBase').value = s.llm_base || '';
    $('#setLlmModel').value = s.llm_model || '';
    $('#setLlmKey').value = s.llm_key || '';
    renderQuota();
    $('#settingsBackdrop').hidden = false;
  }

  function closeSettings() {
    $('#settingsBackdrop').hidden = true;
  }

  function renderQuota() {
    const box = $('#quotaBox');
    if (!$('#settingsBackdrop') || !box) return;
    const rate = state.rate;
    if (!rate || rate.limit <= 0) {
      box.innerHTML =
        '<b>' + esc(t('quotaTitle')) + '</b><span style="flex:1">' + esc(t('statusConnected')) + '</span>';
      return;
    }
    const pct = Math.max(0, Math.min(100, Math.round((Math.max(0, rate.remaining) / rate.limit) * 100)));
    box.innerHTML =
      '<b>' +
      esc(t('quotaTitle')) +
      '</b>' +
      '<div class="quota-bar"><i style="width:' +
      pct +
      '%;background:' +
      (pct > 40 ? 'var(--green-text)' : pct > 12 ? '#bf8700' : 'var(--red-text)') +
      '"></i></div>' +
      '<span>' +
      esc(t('rateInfo', { n: fmtNum(rate.remaining), l: fmtNum(rate.limit) })) +
      '</span>';
  }

  async function saveSettings() {
    const prevToken = (state.settings && state.settings.token) || '';
    const payload = {
      locale: state.locale,
      theme: state.theme,
      token: $('#setToken').value.trim(),
      auto_proxy: $('#setProxy').checked,
      translate_provider: $('#setProvider').value,
      llm_base: $('#setLlmBase').value.trim(),
      llm_model: $('#setLlmModel').value.trim(),
      llm_key: $('#setLlmKey').value.trim()
    };
    try {
      const saved = await invoke('save_settings', { settings: payload });
      state.settings = saved || payload;
      closeSettings();
      applyStaticI18n();
      renderAll();
      if (payload.token !== prevToken) {
        state.zhMap = Object.create(null);
        load(true);
        refreshStatus();
      }
      toast(t('saved'), 'ok');
    } catch (e) {
      toast(msgOf(e), 'err');
    }
  }

  /* ------------------------------------------------------------ 已安装 */

  function openInstalled() {
    renderInstalled();
    $('#installedBackdrop').hidden = false;
    loadInstalled().then(renderInstalled);
  }

  function renderInstalled() {
    $('#installedSub').textContent = t('count', { n: fmtNum(state.installed.length) });
    const body = $('#installedBody');
    if (!state.installed.length) {
      body.innerHTML = '<div class="detail-empty">' + esc(t('emptyInstalled')) + '</div>';
      return;
    }
    body.innerHTML = state.installed
      .map(
        (i) =>
          '<div class="installed-row">' +
          '<span class="tile" data-cat="installed">' +
          Icons.tile('installed', 19) +
          '</span>' +
          '<div class="installed-main"><b>' +
          esc(i.full_name) +
          '</b><span title="' +
          esc(i.path) +
          '">' +
          esc(i.tag || '') +
          ' · ' +
          esc(i.asset) +
          ' · ' +
          esc(fmtBytes(i.size)) +
          '</span></div>' +
          '<button type="button" class="btn btn-sm" data-folder="' +
          esc(i.path) +
          '">' +
          esc(t('openFolder')) +
          '</button>' +
          '<button type="button" class="btn btn-sm btn-danger" data-remove="' +
          esc(i.full_name) +
          '">' +
          esc(t('remove')) +
          '</button>' +
          '</div>'
      )
      .join('');
  }

  async function removeInstalled(full) {
    try {
      state.installed = (await invoke('remove_installed', { fullName: full, deleteFile: false })) || [];
      renderInstalled();
      renderSidebar();
      renderGrid();
      if (state.detail) renderDetail();
      toast(t('removed'), 'ok');
    } catch (e) {
      toast(msgOf(e), 'err');
    }
  }

  /* ------------------------------------------------------------ 排序菜单 */

  function closeMenu() {
    const menu = $('#sortMenu');
    menu.classList.remove('open');
    $('#sortBtn').setAttribute('aria-expanded', 'false');
  }

  function openSortMenu() {
    const menu = $('#sortMenu');
    const btn = $('#sortBtn');
    menu.innerHTML = SORTS.map(
      (s) =>
        '<button type="button" class="menu-item' +
        (s.key === state.sort ? ' active' : '') +
        '" role="menuitem" data-sort="' +
        s.key +
        '"><span>' +
        esc(t(s.label)) +
        '</span>' +
        (s.key === state.sort ? '<span class="tick">' + Icons.check(13) + '</span>' : '') +
        '</button>'
    ).join('');

    const r = btn.getBoundingClientRect();
    menu.classList.add('open');
    const width = menu.offsetWidth || 188;
    menu.style.left = Math.max(8, Math.min(r.right - width, window.innerWidth - width - 8)) + 'px';
    menu.style.top = Math.round(r.bottom + 6) + 'px';
    btn.setAttribute('aria-expanded', 'true');
  }

  /* ------------------------------------------------------------ 事件绑定 */

  function bindEvents() {
    $('#brandMark').innerHTML = Icons.github(28);
    $('#searchIcon').innerHTML = Icons.search(16);
    $('#sortChev').innerHTML = Icons.arrowDown(14);
    $('#refreshIcon').innerHTML =
      '<svg width="15" height="15" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg"><path d="M13.4 8a5.4 5.4 0 1 1-1.6-3.8M13.4 1.9v3.2h-3.2" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>';
    $('#langIcon').innerHTML = Icons.globe(15);
    $('#settingsIcon').innerHTML = Icons.gear(15);
    $('#userAvatar').innerHTML = Icons.github(17);
    $$('.close-ico').forEach((el) => {
      el.outerHTML = Icons.close(16);
    });

    $('#themeBtn').addEventListener('click', toggleTheme);
    $('#langBtn').addEventListener('click', () => setLocale(state.locale === 'zh' ? 'en' : 'zh'));
    $('#settingsBtn').addEventListener('click', openSettings);
    $('#refreshBtn').addEventListener('click', () => {
      const icon = $('#refreshBtn');
      icon.classList.add('spin');
      setTimeout(() => icon.classList.remove('spin'), 900);
      load(true);
      refreshStatus();
    });

    /* 搜索 */
    const input = $('#searchInput');
    const clearBtn = $('#searchClear');
    const runSearch = debounce(() => {
      state.query = input.value.trim();
      clearBtn.hidden = !input.value;
      load(true);
    }, 320);
    input.addEventListener('input', () => {
      clearBtn.hidden = !input.value;
      runSearch();
    });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        state.query = input.value.trim();
        load(true);
      }
    });
    clearBtn.addEventListener('click', () => {
      input.value = '';
      state.query = '';
      clearBtn.hidden = true;
      input.focus();
      load(true);
    });

    document.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && (e.key === 'k' || e.key === 'K')) {
        e.preventDefault();
        input.focus();
        input.select();
      }
      if (e.key === 'Escape') {
        if (!$('#detailBackdrop').hidden) closeDetail();
        else if (!$('#settingsBackdrop').hidden) closeSettings();
        else if (!$('#installedBackdrop').hidden) {
          $('#installedBackdrop').hidden = true;
        } else closeMenu();
      }
    });

    /* 侧边栏 */
    document.addEventListener('click', (e) => {
      const nav = e.target.closest('[data-view]');
      if (!nav) return;
      const view = nav.dataset.view;
      if (view === 'installed') {
        openInstalled();
        return;
      }
      state.view = view;
      renderSidebar();
      load(true);
    });

    /* 排序 */
    const sortBtn = $('#sortBtn');
    sortBtn.addEventListener('click', (e) => {
      e.stopPropagation();
      if ($('#sortMenu').classList.contains('open')) closeMenu();
      else openSortMenu();
    });
    document.addEventListener('click', (e) => {
      if (e.target.closest('#sortMenu')) return;
      if (e.target.closest('#sortBtn')) return;
      closeMenu();
    });
    $('#sortMenu').addEventListener('click', (e) => {
      const item = e.target.closest('[data-sort]');
      if (!item) return;
      state.sort = item.dataset.sort;
      $('#sortLabel').textContent = t(SORTS.find((s) => s.key === state.sort).label);
      closeMenu();
      load(true);
    });

    /* 加载更多按钮在 #pager 里，不在 #grid 内，需单独监听 */
    $('#pager').addEventListener('click', (e) => {
      if (!e.target.closest('[data-more]')) return;
      state.page += 1;
      load(false);
    });

    /* 卡片 */
    $('#grid').addEventListener('click', (e) => {
      const more = e.target.closest('[data-more]');
      if (more) {
        state.page += 1;
        load(false);
        return;
      }
      const clear = e.target.closest('[data-clear]');
      if (clear) {
        state.query = '';
        state.view = 'all';
        $('#searchInput').value = '';
        $('#searchClear').hidden = true;
        renderSidebar();
        load(true);
        return;
      }
      const retry = e.target.closest('[data-retry]');
      if (retry) {
        load(true);
        return;
      }

      const action = e.target.closest('[data-card-action]');
      if (action) {
        e.stopPropagation();
        if (action.dataset.cardAction === 'folder') {
          invoke('open_path', { path: action.dataset.path }).catch((err) => toast(msgOf(err), 'err'));
        } else {
          openDetail(action.dataset.full);
        }
        return;
      }
      const card = e.target.closest('.card');
      if (card && card.dataset.full) openDetail(card.dataset.full);
    });

    $('#grid').addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' && e.key !== ' ') return;
      const card = e.target.closest('.card');
      if (!card) return;
      e.preventDefault();
      openDetail(card.dataset.full);
    });

    /* 详情弹窗 */
    $('#detailModal').addEventListener('click', (e) => {
      if (e.target.closest('[data-close]')) {
        closeDetail();
        return;
      }
      const folder = e.target.closest('[data-folder]');
      if (folder) {
        invoke('open_path', { path: folder.dataset.folder }).catch((err) => toast(msgOf(err), 'err'));
        return;
      }
      const inst = e.target.closest('[data-install-full]');
      if (inst) {
        const assetName = inst.dataset.installName;
        inst.disabled = true;
        startInstall(inst.dataset.installFull, inst.dataset.installTag, assetName).finally(() => {
          inst.disabled = false;
        });
        return;
      }
      const retry = e.target.closest('[data-retry-detail]');
      if (retry && retry.dataset.retryDetail) {
        openDetail(retry.dataset.retryDetail);
      }
    });

    /* 设置弹窗 */
    $('#settingsBackdrop').addEventListener('click', (e) => {
      if (e.target === $('#settingsBackdrop') || e.target.closest('[data-close="settings"]')) closeSettings();
    });
    $('#saveSettings').addEventListener('click', saveSettings);

    /* 已安装弹窗 */
    $('#installedBackdrop').addEventListener('click', (e) => {
      if (e.target === $('#installedBackdrop') || e.target.closest('[data-close="installed"]')) {
        $('#installedBackdrop').hidden = true;
        return;
      }
      const folder = e.target.closest('[data-folder]');
      if (folder) {
        invoke('open_path', { path: folder.dataset.folder }).catch((err) => toast(msgOf(err), 'err'));
        return;
      }
      const rm = e.target.closest('[data-remove]');
      if (rm) removeInstalled(rm.dataset.remove);
    });

    $('#detailBackdrop').addEventListener('click', (e) => {
      if (e.target === $('#detailBackdrop')) closeDetail();
    });

    /* 链接 / 设置入口 */
    document.addEventListener('click', (e) => {
      const opener = e.target.closest('[data-open-url]');
      if (opener) {
        e.preventDefault();
        const url = opener.dataset.openUrl;
        if (url) invoke('open_url', { url }).catch((err) => toast(msgOf(err), 'err'));
        return;
      }
      if (e.target.closest('[data-settings-open]')) openSettings();
    });
  }

  /* ------------------------------------------------------------ 启动 */

  async function boot() {
    bindEvents();

    try {
      const [settings, installed] = await Promise.all([
        invoke('get_settings'),
        invoke('installed_apps')
      ]);
      if (settings) {
        state.settings = settings;
        state.locale = settings.locale === 'en' ? 'en' : 'zh';
        state.theme = settings.theme === 'dark' ? 'dark' : 'light';
      }
      if (Array.isArray(installed)) state.installed = installed;
    } catch (e) {
      toast(msgOf(e), 'err');
    }

    applyStaticI18n();
    renderAll();
    renderGrid();
    renderPager();

    if (!TAURI) {
      $('#grid').innerHTML =
        '<div class="empty"><b>' + esc(t('loadFailed')) + '</b><p>请通过 Tauri 桌面应用运行。</p></div>';
      return;
    }

    TAURI.event.listen('install-progress', (evt) => onProgress(evt.payload));

    load(true);
    refreshStatus();
  }

  document.addEventListener('DOMContentLoaded', boot);
})();
