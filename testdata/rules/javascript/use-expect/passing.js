import { it } from 'vitest';
it("asserts", () => {
  expect(go()).toBe(undefined);
});
it("asserts softly", () => {
  expect.soft(go()).toBe(undefined);
});
it("is only a name", "not a function");
describe("suite", () => {
  go();
});
// it("x", () => { go(); }) in a comment
const text = 'it("x", () => { go(); })';
it("asserts through a helper", () => {
  expectMatch(go());
});
