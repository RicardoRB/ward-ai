import { it } from 'vitest';
declare function go(): void;
it("does something", () => {
  go();
});
it("does it async", async () => {
  await go();
});
