export function isApi(path: string): boolean {
  return /^api/.test(path);
}

export function isMarkdown(name: string): boolean {
  return /notes_v2$/.test(name);
}
