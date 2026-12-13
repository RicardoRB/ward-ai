import { it } from 'vitest';
declare function go(): void;
declare function expect(value: unknown): { toBe(v: unknown): void; soft: (v: unknown) => { toBe(v: unknown): void } };
it("asserts", () => {
  expect(go()).toBe(undefined);
});
it("asserts softly", () => {
  expect.soft(go()).toBe(undefined);
});
it("is only a name", "not a function" as unknown as () => void);
describe("suite", () => {
  go();
});
// it("x", () => { go(); }) in a comment
const text = 'it("x", () => { go(); })';
declare function expectMatch(value: unknown): void;
it("asserts through a helper", () => {
  expectMatch(go());
});
