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

// GET /users/123
export const z1 = 1;

// tar.gz, dir/file.txt
export const z2 = 2;

// faster, simpler, safer
export const z3 = 3;

// 404
export const z4 = 4;

// Object.assign
export const z5 = 5;

// src/app/Listener.tsx
export const z6 = 6;

// any/unknown/void/default
export const z7 = 7;

// number & { [brand]: true }
export const z8 = 8;

// Wrapper<A & B, C>
export const z9 = 9;

// app.get(path, handler)
export const z10 = 10;

// experimental
// todo
export const z11 = 11;

// lt;
export const y1 = 1;

// filename;
// fileType;
// overwrite;
export const y2 = 2;

// -3.40e38, 3.40e38;
export const y3 = 3;

// ("Value must hold exactly 4 items");
export const y4 = 4;

// app.on(method, path, ...handlers)
export const y5 = 5;

// Unsupported (error-throwing)
export const y6 = 6;

// Note (see-below)
export const y7 = 7;

// e.g. client().path.toString()
export const x1 = 1;

// Upload as UTF-8 (default)
export const p1 = 1;

// see the guide (chapter two)
export const p2 = 2;

// Retry later (once)
export const p3 = 3;

// Size in bytes (approx.)
export const p4 = 4;

// TODO: send the user
// once the server is back
export const onlyMark = 1;

// Call it like this:
// send(user);
export const introduced = 2;

// @example
// send(user);
export const documented = 3;

// The callback is bound in the constructor
// app.get(path, handler)
export const usage = 4;
