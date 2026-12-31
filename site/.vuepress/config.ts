import { readFileSync } from 'node:fs'
import { defineUserConfig } from 'vuepress'
import { defaultTheme } from '@vuepress/theme-default'
import { viteBundler } from '@vuepress/bundler-vite'
import { mediaPlugin } from './markdown/media'
import { GUIDE_GROUPS } from './data/navigation'
import type { Locale } from './data/navigation'

/** English guide pages that can redirect to their Chinese version, e.g. `guide/tables.html`. */
const GUIDE_PAGES = GUIDE_GROUPS.en.flatMap((group) => group.items.map((item) => item.link.slice(1)))

/** The site documents the version in this checkout; the workspace manifest is its only source. */
const cargoToml = readFileSync(new URL('../../Cargo.toml', import.meta.url), 'utf8')
const version = cargoToml.match(/^\[workspace\.package\][^[]*?^version = "([^"]+)"/m)?.[1]
if (!version) throw new Error('No [workspace.package] version in Cargo.toml')

const sidebarFor = (locale: Locale) => {
  const groups = GUIDE_GROUPS[locale].map((group) => ({
    text: group.text,
    children: group.items.map((item) => ({ text: item.text, link: item.link })),
  }))
  return { [locale === 'zh' ? '/zh/guide/' : '/guide/']: groups }
}

export default defineUserConfig({
  base: '/debe/',
  lang: 'en-US',
  title: 'DeBe',
  description: 'A lightweight, native, Navicat-style database GUI written in Rust.',
  head: [
    ['link', { rel: 'icon', href: '/debe/images/logo.png' }],
    ['meta', { name: 'theme-color', content: '#000000' }],
    [
      'script',
      {},
      `(function () {
  try {
    var saved = window.localStorage.getItem('vuepress-color-scheme');
    var dark = saved === 'dark' || (!saved && window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches);
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  } catch (error) {
    /* storage or matchMedia unavailable: fall back to the light theme */
  }
})();`,
    ],
    [
      'script',
      {},
      `(function () {
  try {
    var base = '/debe/';
    var path = window.location.pathname;
    var root = ['', 'index.html', 'zh/', 'zh/index.html'].some(function (page) {
      return path === base + page;
    });
    if (root) {
      var guide = path.startsWith(base + 'zh/') ? 'zh/guide/workspace.html' : 'guide/workspace.html';
      window.location.replace(base + guide + window.location.search);
      return;
    }
    var pages = ${JSON.stringify(GUIDE_PAGES)};
    if (path.indexOf(base) !== 0) return;
    var rel = path.slice(base.length);
    if (rel.indexOf('zh/') === 0 || pages.indexOf(rel) === -1) return;
    var saved = window.localStorage.getItem('rg-locale');
    if (saved === 'en') return;
    var prefersChinese = /^zh/i.test(window.navigator.language || '');
    if (saved === 'zh' || (!saved && prefersChinese)) {
      window.location.replace(base + 'zh/' + rel + window.location.search + window.location.hash);
    }
  } catch (error) {
    /* storage unavailable: keep the page as requested */
  }
})();`,
    ],
  ],

  locales: {
    '/': {
      lang: 'en-US',
      title: 'DeBe',
      description: 'A lightweight, native, Navicat-style database GUI written in Rust.',
    },
    '/zh/': {
      lang: 'zh-CN',
      title: 'DeBe',
      description: '用 Rust 编写的轻量原生数据库管理工具，操作习惯对齐 Navicat。',
    },
  },

  bundler: viteBundler({
    viteOptions: { define: { __DEBE_VERSION__: JSON.stringify(version) } },
  }),

  extendsMarkdown: (md) => {
    md.use(mediaPlugin)
  },

  theme: defaultTheme({
    logo: '/images/logo.png',
    logoDark: '/images/logo.png',
    repo: 'quyenexist/debe',
    docsDir: '.',
    sidebarDepth: 2,
    editLink: false,
    contributors: false,
    lastUpdated: false,
    colorMode: 'auto',
    colorModeSwitch: true,
    themePlugins: { prismjs: { lineNumbers: false } },
    navbar: [
      { text: 'Guide', link: '/guide/workspace.html' },
    ],
    sidebar: sidebarFor('en'),
    locales: {
      '/': {
        sidebarDepth: 2,
        selectLanguageName: 'English',
        selectLanguageText: 'Languages',
        navbar: [
          { text: 'Guide', link: '/guide/workspace.html' },
        ],
        sidebar: sidebarFor('en'),
      },
      '/zh/': {
        sidebarDepth: 2,
        selectLanguageName: '简体中文',
        selectLanguageText: '选择语言',
        navbar: [
          { text: '指南', link: '/zh/guide/workspace.html' },
        ],
        sidebar: sidebarFor('zh'),
      },
    },
  }),
})
