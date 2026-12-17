// parseInt(text) in a comment
const text = "parseInt(text) NaN Infinity";
const a = Number.parseInt(text, 10);
const b = Number.parseFloat(text);
const c = Number.isNaN(value);
const d = Number.NEGATIVE_INFINITY;
const e = { parseInt: 1 };
const f = tools.parseInt(text);
