/* 内置 SVG 图标（离线可用，不依赖字体或网络） */
(function () {
  'use strict';

  const wrap = (size, body, vb) =>
    `<svg width="${size}" height="${size}" viewBox="${vb || '0 0 16 16'}" fill="none" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">${body}</svg>`;

  const CATEGORY_GLYPHS = {
    privacy: '<path d="M8 1.3 13.5 3v4.5c0 3.5-2.3 5.8-5.5 7.1-3.2-1.3-5.5-3.6-5.5-7.1V3L8 1.3Z" fill="currentColor"/><path d="M8 5.4v2.2M8 9.9h.01" stroke="#fff" stroke-width="1.7" stroke-linecap="round"/>',
    media: '<rect x="1.8" y="2.6" width="12.4" height="10.8" rx="2.2" fill="currentColor"/><path d="M6.8 5.6v4.8l4-2.4-4-2.4Z" fill="#fff"/>',
    productivity: '<rect x="2.2" y="2.2" width="11.6" height="11.6" rx="2.2" fill="currentColor"/><path d="M4.8 6h4.6M4.8 8.4h6.6M4.8 10.8h4" stroke="#fff" stroke-width="1.4" stroke-linecap="round"/>',
    networking: '<circle cx="8" cy="8" r="2.2" fill="currentColor"/><circle cx="3.2" cy="4" r="1.5" fill="currentColor"/><circle cx="12.8" cy="4" r="1.5" fill="currentColor"/><circle cx="3.2" cy="12" r="1.5" fill="currentColor"/><circle cx="12.8" cy="12" r="1.5" fill="currentColor"/><path d="M4.4 4.9 6.4 6.6M11.6 4.9 9.6 6.6M4.4 11.1 6.4 9.4M11.6 11.1 9.6 9.4" stroke="currentColor" stroke-width="1.2"/>',
    devtools: '<rect x="1.8" y="2.4" width="12.4" height="11.2" rx="2" fill="currentColor"/><path d="m5 6.2 2.2 1.9L5 10M8.6 10.6h2.6" stroke="#fff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>',
    other: '<rect x="2" y="2" width="5" height="5" rx="1.3" fill="currentColor"/><rect x="9" y="2" width="5" height="5" rx="1.3" fill="currentColor" opacity=".75"/><rect x="2" y="9" width="5" height="5" rx="1.3" fill="currentColor" opacity=".75"/><rect x="9" y="9" width="5" height="5" rx="1.3" fill="currentColor" opacity=".5"/>',
    all: '<rect x="1.6" y="1.6" width="5.4" height="5.4" rx="1.4" fill="currentColor"/><rect x="9" y="1.6" width="5.4" height="5.4" rx="1.4" fill="currentColor" opacity=".8"/><rect x="1.6" y="9" width="5.4" height="5.4" rx="1.4" fill="currentColor" opacity=".8"/><rect x="9" y="9" width="5.4" height="5.4" rx="1.4" fill="currentColor" opacity=".6"/>',
    installed: '<path d="M3.2 8.4 6 11.2l6.8-7" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>'
  };

  window.Icons = {
    github(size) {
      return wrap(
        size || 24,
        '<path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.405 3-.405s2.04.138 3 .405c2.295-1.552 3.3-1.23 3.3-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12" fill="currentColor"/>',
        '0 0 24 24'
      );
    },
    search(size) {
      return wrap(size || 16, '<circle cx="7" cy="7" r="4.6" stroke="currentColor" stroke-width="1.6"/><path d="m10.6 10.6 3.6 3.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>');
    },
    arrowDown(size) {
      return wrap(size || 14, '<path d="m4 6 4 4 4-4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>');
    },
    check(size) {
      return wrap(size || 14, '<path d="M3 8.5 6.3 11.8 13 4.8" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>');
    },
    star(size) {
      return wrap(size || 14, '<path d="M8 1.5l1.92 3.9 4.3.63-3.11 3.03.73 4.28L8 11.32l-3.84 2.02.73-4.28L1.78 6.03l4.3-.63L8 1.5Z" fill="currentColor"/>');
    },
    fork(size) {
      return wrap(size || 14, '<path d="M5 5.372v.878c0 .414.336.75.75.75h4.5a.75.75 0 0 0 .75-.75v-.878a2.25 2.25 0 1 1 1.5 0v.878a2.25 2.25 0 0 1-2.25 2.25h-1.5v2.128a2.251 2.251 0 1 1-1.5 0V8.5h-1.5A2.25 2.25 0 0 1 3.5 6.25v-.878a2.25 2.25 0 1 1 1.5 0ZM5 3.25a.75.75 0 1 0-1.5 0 .75.75 0 0 0 1.5 0Zm6.75.75a.75.75 0 1 0 0-1.5.75.75 0 0 0 0 1.5Zm-3 8.75a.75.75 0 1 0-1.5 0 .75.75 0 0 0 1.5 0Z" fill="currentColor"/>');
    },
    download(size) {
      return wrap(size || 16, '<path d="M8 2v8m0 0 3.2-3.2M8 10 4.8 6.8M2.5 13.2h11" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>');
    },
    folder(size) {
      return wrap(size || 16, '<path d="M1.8 4.3c0-.7.6-1.3 1.3-1.3h3l1.4 1.7h5.4c.7 0 1.3.6 1.3 1.3v5.4c0 .7-.6 1.3-1.3 1.3H3.1c-.7 0-1.3-.6-1.3-1.3V4.3Z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>');
    },
    external(size) {
      return wrap(size || 14, '<path d="M6.5 3H3.4C2.6 3 2 3.6 2 4.4v8.2c0 .8.6 1.4 1.4 1.4h8.2c.8 0 1.4-.6 1.4-1.4V9.5M9 2h5v5M14 2 7.5 8.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>');
    },
    close(size) {
      return wrap(size || 16, '<path d="m4 4 8 8M12 4l-8 8" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>');
    },
    moon(size) {
      return wrap(size || 15, '<path d="M13.6 10.1A6 6 0 0 1 5.9 2.4a6 6 0 1 0 7.7 7.7Z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/>');
    },
    sun(size) {
      return wrap(size || 15, '<circle cx="8" cy="8" r="3" stroke="currentColor" stroke-width="1.5"/><path d="M8 1v1.8M8 13.2V15M1 8h1.8M13.2 8H15M3.1 3.1l1.3 1.3M11.6 11.6l1.3 1.3M12.9 3.1l-1.3 1.3M4.4 11.6l-1.3 1.3" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>');
    },
    globe(size) {
      return wrap(size || 15, '<circle cx="8" cy="8" r="6.2" stroke="currentColor" stroke-width="1.5"/><path d="M1.8 8h12.4M8 1.8c1.7 1.8 2.6 3.9 2.6 6.2S9.7 12.4 8 14.2C6.3 12.4 5.4 10.3 5.4 8S6.3 3.6 8 1.8Z" stroke="currentColor" stroke-width="1.4"/>');
    },
    gear(size) {
      return wrap(size || 16, '<path d="M8 5.6A2.4 2.4 0 1 0 8 10.4 2.4 2.4 0 0 0 8 5.6Z" stroke="currentColor" stroke-width="1.4"/><path d="M13.1 9.6a5.5 5.5 0 0 0 0-3.2l-1.6-.3-.5-1.2.9-1.4a6.5 6.5 0 0 0-2.7-1.6L8.1 3.4h-1.3l-1-1.5a6.5 6.5 0 0 0-2.8 1.6l.9 1.4-.5 1.2-1.6.3a5.5 5.5 0 0 0 0 3.2l1.6.3.5 1.2-.9 1.4a6.5 6.5 0 0 0 2.8 1.6l1-1.5h1.3l1 1.5a6.5 6.5 0 0 0 2.8-1.6l-.9-1.4.5-1.2 1.6-.3Z" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/>');
    },
    package(size) {
      return wrap(size || 16, '<path d="M8 1.8 14 5v6L8 14.2 2 11V5l6-3.2Z" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/><path d="m2.2 5.1 5.8 3 5.8-3M8 8.2v5.8" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/>');
    },
    externalSmall(size) {
      return wrap(size || 12, '<path d="M5 2.4H2.6c-.5 0-.9.4-.9.9v9.1c0 .5.4.9.9.9h9.1c.5 0 .9-.4.9-.9V10M9.4 1.4h4.2v4.2M13.6 1.4 7.4 7.6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>');
    },
    tile(cat, size) {
      const glyph = CATEGORY_GLYPHS[cat] || CATEGORY_GLYPHS.other;
      return wrap(size || 22, glyph);
    }
  };
})();
