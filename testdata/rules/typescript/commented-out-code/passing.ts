// deprecated
export const a = 1;

// Note: see below
// TODO: tidy this up
export const b = 2;

// https://example.com/docs
export const c = 3;

// Returns the sum of two numbers, rounded down.
// The caller owns the array (it is not copied).
export function sum(x: number, y: number): number {
  return Math.floor(x + y);
}

// key = value
// Call setup() before using this class
export const d = 4;

// foo (bar)
export const e = 5;

/* const f = compute(); */
/**
 * const g = compute();
 * if (g) { run(); }
 */
export const h = 6;

// @example
// const i = compute();
export const j = 7;

// ```ts
// const k = run();
// ```
export const l = 8;

// eslint-disable-next-line no-console
// const m = run();
export const n = 9;

// @ts-expect-error because the value is unknown
// const o = run();
export const p = 10;

// #region helpers
export const q = 11;
// #endregion

/// <reference types="node" />
export const r = 12;

export const s = 13; // t = 14;
export const u = "// const v = run();";
export const w = `// const x = run();`;

// a sentence that mentions return and throw but is not code
// and ends here
export const y = 15;
