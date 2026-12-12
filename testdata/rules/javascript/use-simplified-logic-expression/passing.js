const a = Math.random() > 0.5;
const b = Math.random() > 0.2;
const first = a && b;
const second = !(a && b);
const third = !a || b;
const fourth = a ?? b;
// true && a, false || b, null ?? a and !a || !b in a comment
const text = "true && a, false || b, null ?? a and !a || !b in a string";
