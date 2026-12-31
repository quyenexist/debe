export type Locale = 'en' | 'zh'

export type GuideGroupId = 'start' | 'data' | 'operations' | 'objects' | 'debe' | 'reference'

export interface GuideLink {
  text: string
  link: string
}

export interface GuideGroup {
  id: GuideGroupId
  text: string
  items: GuideLink[]
}

export const GUIDE_GROUPS: Record<Locale, GuideGroup[]> = {
  en: [
    {
      id: 'start',
      text: 'Getting Started',
      items: [
        { text: 'The main window', link: '/guide/workspace.html' },
        { text: 'Connections', link: '/guide/connections.html' },
      ],
    },
    {
      id: 'data',
      text: 'Data',
      items: [
        { text: 'Tables & data grid', link: '/guide/tables.html' },
        { text: 'Table designer', link: '/guide/table-designer.html' },
        { text: 'Queries', link: '/guide/queries.html' },
        { text: 'Import & export', link: '/guide/import-export.html' },
        { text: 'Redis', link: '/guide/redis.html' },
      ],
    },
    {
      id: 'operations',
      text: 'Operations',
      items: [
        { text: 'Backup & restore', link: '/guide/backup.html' },
        { text: 'Sync', link: '/guide/sync.html' },
      ],
    },
    {
      id: 'objects',
      text: 'Objects',
      items: [
        { text: 'Views', link: '/guide/views.html' },
        { text: 'Functions & procedures', link: '/guide/functions.html' },
        { text: 'Users & privileges', link: '/guide/users.html' },
        { text: 'Extensions', link: '/guide/extensions.html' },
      ],
    },
    {
      id: 'debe',
      text: 'Only in DeBe',
      items: [
        { text: 'Search tables or commands', link: '/guide/command-search.html' },
        { text: 'WHERE bar', link: '/guide/where-bar.html' },
        { text: 'Transactions', link: '/guide/transactions.html' },
        { text: 'Stop and limit queries', link: '/guide/query-limits.html' },
        { text: 'Query history', link: '/guide/query-history.html' },
        { text: 'SSH host keys', link: '/guide/ssh-host-keys.html' },
        { text: 'Password encryption key', link: '/guide/password-key.html' },
        { text: 'MCP for AI clients', link: '/guide/mcp.html' },
      ],
    },
    {
      id: 'reference',
      text: 'Reference',
      items: [
        { text: 'Supported engines', link: '/guide/engines.html' },
        { text: 'Settings', link: '/guide/settings.html' },
        { text: 'Keyboard shortcuts', link: '/guide/shortcuts.html' },
        { text: 'FAQ', link: '/guide/faq.html' },
      ],
    },
  ],
  zh: [
    {
      id: 'start',
      text: '开始使用',
      items: [
        { text: '主界面', link: '/zh/guide/workspace.html' },
        { text: '连接', link: '/zh/guide/connections.html' },
      ],
    },
    {
      id: 'data',
      text: '数据',
      items: [
        { text: '表与数据网格', link: '/zh/guide/tables.html' },
        { text: '表设计器', link: '/zh/guide/table-designer.html' },
        { text: '查询', link: '/zh/guide/queries.html' },
        { text: '导入与导出', link: '/zh/guide/import-export.html' },
        { text: 'Redis', link: '/zh/guide/redis.html' },
      ],
    },
    {
      id: 'operations',
      text: '运维',
      items: [
        { text: '备份与还原', link: '/zh/guide/backup.html' },
        { text: '同步', link: '/zh/guide/sync.html' },
      ],
    },
    {
      id: 'objects',
      text: '对象',
      items: [
        { text: '视图', link: '/zh/guide/views.html' },
        { text: '函数与存储过程', link: '/zh/guide/functions.html' },
        { text: '用户与权限', link: '/zh/guide/users.html' },
        { text: '扩展（PostgreSQL）', link: '/zh/guide/extensions.html' },
      ],
    },
    {
      id: 'debe',
      text: 'DeBe 独有功能',
      items: [
        { text: '搜索表或命令', link: '/zh/guide/command-search.html' },
        { text: 'WHERE 栏', link: '/zh/guide/where-bar.html' },
        { text: '事务', link: '/zh/guide/transactions.html' },
        { text: '停止与限制查询', link: '/zh/guide/query-limits.html' },
        { text: '查询历史', link: '/zh/guide/query-history.html' },
        { text: 'SSH 主机密钥', link: '/zh/guide/ssh-host-keys.html' },
        { text: '密码加密密钥', link: '/zh/guide/password-key.html' },
        { text: 'AI 客户端 MCP', link: '/zh/guide/mcp.html' },
      ],
    },
    {
      id: 'reference',
      text: '参考',
      items: [
        { text: '支持的引擎', link: '/zh/guide/engines.html' },
        { text: '设置', link: '/zh/guide/settings.html' },
        { text: '快捷键', link: '/zh/guide/shortcuts.html' },
        { text: '常见问题', link: '/zh/guide/faq.html' },
      ],
    },
  ],
}

/** Normalise a route or sidebar link for comparing against the current route path. */
export function normalizePath(path: string): string {
  const decoded = decodeURI(path).replace(/\/index\.html$/, '/')
  const trimmed = decoded.replace(/\/+$/, '')
  return trimmed || '/'
}
