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
let stored = "";
export const box = {
  get text() {
    return stored;
  },
  set text(next: string) {
    stored = next;
  },
};
const reversed = {
  set size(next: number) {
    stored = String(next);
  },
  get size() {
    return stored.length;
  },
};
const usedNames = ["a"];
export const twoSpreads = { ...usedNames.map(n => n), ...usedNames.map(n => n) };
