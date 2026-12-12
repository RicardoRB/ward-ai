export function isApi(path) {
  return /^api/.test(path);
}

export function isMarkdown(name) {
  return /notes_v2$/.test(name);
}
