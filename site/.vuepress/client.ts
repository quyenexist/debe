import { defineClientConfig } from 'vuepress/client'
import AdSlot from './components/AdSlot.vue'
import SiteLayout from './layouts/Layout.vue'
import NotFound from './layouts/NotFound.vue'
import { initAnalytics } from './analytics'
import './styles/index.scss'

export default defineClientConfig({
  enhance({ app, router }) {
    app.component('AdSlot', AdSlot)

    // 51.LA pageviews and download/repository click events (production host only).
    initAnalytics()

    // Remember the language the visitor is actually on. The inline script in the site head uses
    // this preference when opening English documentation links.
    if (typeof window !== 'undefined') {
      router.afterEach((to) => {
        try {
          const chinese = to.path === '/zh' || to.path.startsWith('/zh/')
          window.localStorage.setItem('rg-locale', chinese ? 'zh' : 'en')
        } catch {
          /* storage unavailable: keep the browser default */
        }
      })
    }
  },
  layouts: {
    Layout: SiteLayout,
    NotFound,
  },
})
