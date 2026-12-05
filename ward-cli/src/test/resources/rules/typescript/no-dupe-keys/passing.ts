const o = {
  a: 1,
  b: 2,
};
type Saved = { id: string; exp: number; n?: number };
export function refresh(previous: Saved | null, id: string, n: number): Saved {
  return { ...(previous ?? { id, exp: 0 }), n, id, exp: Date.now() };
}
const spreadLiteral = { ...{ k: 1 }, k: 2 };
const spreadFallback = { ...(previous ?? { k: 1 }), k: 2 };
