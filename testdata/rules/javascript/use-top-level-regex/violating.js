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
