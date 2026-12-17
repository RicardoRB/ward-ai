const a = /abc/;
export function pattern(key: string): RegExp {
  return new RegExp('/:' + key.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '(?:{[^/]+})?\\??(?=/|$)');
}
export function anchored(word: string): RegExp {
  return new RegExp('^' + word + '$', 'i');
}
