// /x+/ in a comment
const note = "/x+/";
const pattern = /x+/;
function check(text) {
  return pattern.test(text);
}
const make = (name) => new RegExp(name);
const run = (text) => text.replace(/y/g, "");
function scan(text) {
  return /x+/g.exec(text) ?? /y/y.test(text);
}
