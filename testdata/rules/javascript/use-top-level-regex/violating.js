function check(text) {
  return /x+/.test(text);
}
const run = (text) => text.replace(/y/g, "");
