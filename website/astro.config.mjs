import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import starlightLinksValidator from 'starlight-links-validator';

const repository = process.env.GITHUB_REPOSITORY ?? 'ward-ai/ward-ai';
const [owner, repo] = repository.split('/');
const site = (process.env.SITE_URL || `https://${owner}.github.io`).replace(/\/+$/, '');
const rawBasePath = process.env.BASE_PATH || (repo === `${owner}.github.io` ? '/' : `/${repo}/`);
const normalizedBasePath = rawBasePath.replace(/^\/+|\/+$/g, '');
const base = normalizedBasePath ? `/${normalizedBasePath}/` : '/';
const basePrefix = base === '/' ? '' : base.slice(0, -1);

function prefixMarkdownLinks() {
  return (tree) => {
    const visit = (node) => {
      const isLinkNode = ['link', 'image', 'definition'].includes(node.type);
      if (isLinkNode && typeof node.url === 'string') {
        const isRootRelative = node.url.startsWith('/') && !node.url.startsWith('//');
        if (basePrefix && isRootRelative && !node.url.startsWith(`${basePrefix}/`)) {
          node.url = `${basePrefix}${node.url}`;
        }
      }
      for (const child of node.children ?? []) visit(child);
    };
    visit(tree);
  };
}

export default defineConfig({
  site,
  base,
  markdown: { remarkPlugins: [prefixMarkdownLinks] },
  integrations: [
    starlight({
      title: 'Ward',
      description: 'The quality gate for AI coding agents.',
      favicon: '/favicon.svg',
      defaultLocale: 'root',
      locales: { root: { label: 'English', lang: 'en' }, es: { label: 'Español', lang: 'es' } },
      social: [{ icon: 'github', label: 'GitHub', href: `https://github.com/${repository}` }],
      editLink: { baseUrl: `https://github.com/${repository}/edit/main/website/src/content/docs/` },
      plugins: [starlightLinksValidator()],
      sidebar: [
        { label: 'Start here', translations: { es: 'Empieza aquí' }, items: [{ label: 'Overview', translations: { es: 'Resumen' }, link: '/' }, { label: 'Installation', translations: { es: 'Instalación' }, link: '/getting-started/installation/' }, { label: 'How it works', translations: { es: 'Cómo funciona' }, link: '/getting-started/how-it-works/' }, { label: 'Quick start', translations: { es: 'Inicio rápido' }, link: '/getting-started/quick-start/' }] },
        { label: 'Commands', items: [{ label: 'detect', link: '/commands/detect/' }, { label: 'init', link: '/commands/init/' }, { label: 'check', link: '/commands/check/' }, { label: 'integrate', link: '/commands/integrate/' }, { label: 'doctor', link: '/commands/doctor/' }, { label: 'hotspots', link: '/commands/hotspots/' }, { label: 'format', link: '/commands/format/' }, { label: 'loop', link: '/commands/loop/' }, { label: 'hook', link: '/commands/hook/' }, { label: 'rules', link: '/commands/rules/' }, { label: 'vulnerabilities', link: '/commands/vulnerabilities/' }, { label: 'sbom and licenses', link: '/commands/sbom/' }, { label: 'telemetry', link: '/reference/telemetry/' }] },
        { label: 'Configuration', items: [{ label: 'ward.toml', link: '/configuration/ward-toml/' }, { label: 'Quality gates', link: '/configuration/gates/' }, { label: 'Secret detection', link: '/configuration/secrets/' }, { label: 'vulnerabilities', link: '/configuration/vulnerabilities/' }, { label: 'dependency-trust', link: '/configuration/dependency-trust/' }, { label: 'Learning', link: '/configuration/learning/' }, { label: 'ward-rules.toml', link: '/configuration/ward-rules/' }, { label: 'ward-architecture.toml', link: '/configuration/ward-architecture/' }, { label: 'EditorConfig', link: '/configuration/editorconfig/' }] },
        { label: 'Guides', items: [{ label: 'CI/CD', link: '/guides/ci-cd/' }, { label: 'Turborepo', link: '/guides/turborepo/' }, { label: 'Spring Boot', link: '/guides/spring-boot/' }, { label: 'Django', link: '/guides/django/' }, { label: 'FastAPI', link: '/guides/fastapi/' }, { label: 'Vite and TypeScript', link: '/guides/vite-typescript/' }] },
        { label: 'Reference', items: [{ label: 'JSON output', link: '/reference/json-output/' }, { label: 'Writing taint specs', link: '/reference/taint-specs/' }, { label: 'Java security rules', link: '/reference/java-security-rules/' }, { label: 'Rule reference', link: '/reference/rules/' }, { label: 'Build policy rules', link: '/reference/build-policy-rules/' }, { label: 'TypeScript and JavaScript security rules', link: '/rules/node-security/' }, { label: 'What stays external', link: '/reference/external-tools/' }, { label: 'Exit codes', link: '/reference/exit-codes/' }, { label: 'Environment variables', link: '/reference/environment-variables/' }] },
        { label: 'Integrations', items: [{ label: 'Claude Code', link: '/integrations/claude-code/' }, { label: 'OpenCode', link: '/integrations/opencode/' }, { label: 'Native harnesses', link: '/integrations/native-harnesses/' }, { label: 'Quality hooks', link: '/integrations/quality-hooks/' }, { label: 'Agent skills', link: '/integrations/agent-skills/' }] },
        { label: 'Project', items: [{ label: 'FAQ', link: '/faq/' }, { label: 'Security', link: '/security/' }, { label: 'Architecture', link: '/architecture/' }] },
      ],
    }),
  ],
});
