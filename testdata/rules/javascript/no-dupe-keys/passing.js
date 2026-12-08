const o = {
  a: 1,
  b: 2,
};
const spreadLiteral = { ...{ k: 1 }, k: 2 };
const spreadFallback = { ...(previous ?? { k: 1 }), k: 2 };
let stored = "";
export const box = {
  get text() {
    return stored;
  },
  set text(next) {
    stored = next;
  },
};
const used = ["a"];
const twoSpreads = { ...used.map(n => n), ...used.map(n => n) };
const plainSpreads = { ...used, ...stored };
