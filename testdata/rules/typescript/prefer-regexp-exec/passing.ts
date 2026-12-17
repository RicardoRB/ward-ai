// text.match(/x+/) in a comment
const note = "text.match(/x+/)";
const a = text.match(/x+/g);
const b = /x+/.exec(text);
const c = text.match(pattern);
const d = text.match(/x/gi);
const e = text.matchAll(/x/g);
