if (text.match(/x/)) {
  run();
}
if (/x/.exec(text)) {
  run();
}
const missing = !text.match(/y/);
const kind = text.match(/z/) ? 1 : 2;
