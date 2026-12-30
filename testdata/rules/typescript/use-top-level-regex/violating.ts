function check(text) {
  return /x+/.test(text);
}
function match(text) {
  return /z/i.test(text);
}
function restarted(text) {
  return [text.replace(/y/g, ""), text.match(/a/g), text.matchAll(/b/g), text.split(/c/g)];
}
function held(text) {
  const spaces = /\s+/g;
  return text.replaceAll(spaces, " ");
}
export function first(s) {
  const re = /a/g;
  return s.replace(re, '');
}
export function second(s, o) {
  const re = /a/g;
  o.re(s);
  return s.replace(re, '');
}
export function third(s: string) {
  const pattern: RegExp = /a/g;
  return s.replace(pattern, '');
}
