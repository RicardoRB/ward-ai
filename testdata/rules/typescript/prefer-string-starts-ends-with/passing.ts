export function isApi(path: string): boolean {
  return path.startsWith('api') && /^api\/v[0-9]+/.test(path);
}

export function isMarkdown(name: string): boolean {
  return name.endsWith(".md") || /\.md$/i.test(name) || /.md$/.test(name);
}

export function mentions(text: string): boolean {
  // /^api/.test(path) written in a comment
  const sample = '/^api/.test(path)';
  return /api/.test(text) || text === sample;
}
