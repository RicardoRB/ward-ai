export function isApi(path) {
  return path.startsWith('api') && /^api\/v[0-9]+/.test(path);
}

export function isMarkdown(name) {
  return name.endsWith(".md") || /\.md$/i.test(name) || /.md$/.test(name);
}

export function mentions(text) {
  // /^api/.test(path) written in a comment
  const sample = '/^api/.test(path)';
  return /api/.test(text) || text === sample;
}
