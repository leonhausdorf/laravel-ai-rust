import { defineConfig } from 'vitepress'

export default defineConfig({
  title: 'Laravel AI for Rust',
  description: 'Agents, tools, MCP, streaming and chat bots for Laravel for Rust.',
  lang: 'en-US',
  cleanUrls: true,
  lastUpdated: true,
  srcExclude: ['coverage/**'],
  themeConfig: {
    nav: [
      { text: 'Docs', link: '/installation' },
      { text: 'Roadmap', link: 'https://github.com/leonhausdorf/laravel-ai-rust/blob/main/UPSTREAM.md' },
    ],
    sidebar: [
      {
        text: 'Getting Started',
        items: [
          { text: 'Introduction', link: '/introduction' },
          { text: 'Installation', link: '/installation' },
        ],
      },
    ],
    socialLinks: [{ icon: 'github', link: 'https://github.com/leonhausdorf/laravel-ai-rust' }],
    editLink: {
      pattern: 'https://github.com/leonhausdorf/laravel-ai-rust/edit/main/docs/:path',
    },
    search: { provider: 'local' },
    footer: {
      message: 'Community port, not affiliated with or endorsed by Laravel. Released under the MIT License.',
    },
  },
})
