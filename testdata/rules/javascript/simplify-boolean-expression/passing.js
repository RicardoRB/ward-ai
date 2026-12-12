// !true in a comment
const note = "x && true";
const a = !x;
const b = x && y;
const c = x || y;
const d = x ?? false;
const e = x || false;
const f = x && true;
const g = options.coerce || false;

// With a truthy-or-falsy x these two give back x, not a boolean, so the literal is no noise.
const e = x && true;
const f = x || false;
