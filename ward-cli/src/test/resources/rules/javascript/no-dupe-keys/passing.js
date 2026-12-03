const o = {
  a: 1,
  b: 2,
};
const spreadLiteral = { ...{ k: 1 }, k: 2 };
const spreadFallback = { ...(previous ?? { k: 1 }), k: 2 };
