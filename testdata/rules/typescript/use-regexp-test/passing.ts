// if (text.match(/x/)) {} in a comment
const note = "if (text.match(/x/)) {}";
if (/x/.test(text)) {
  run();
}
if (pattern.test(text)) {
  run();
}
const found = /x/.exec(text);
const parts = text.match(/y/);
