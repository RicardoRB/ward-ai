// /x+/ in a comment
const note = "/x+/";
const pattern = /x+/;
function check(text) {
  return pattern.test(text);
}
const make = (name) => new RegExp(name);
function scan(text) {
  return /x+/g.exec(text) ?? /y/y.test(text);
}
function kept(text) {
  const cursor = /k+/g;
  return cursor.exec(text);
}
function sticky(text) {
  return text.replace(/s/y, "");
}
function mixed(text) {
  const shared = /m/g;
  return [text.replace(shared, ""), shared.test(text)];
}
