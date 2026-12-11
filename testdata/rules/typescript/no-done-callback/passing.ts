// it("x", (done) => {}) in a comment
const note = 'it("x", (done) => {})';
it("works", async () => {
  await run();
});
it("empty", () => {});
test("fixtures", async ({ page }) => {
  await page.goto("/");
});
helper((done) => {
  done();
});
it("nested", () => {
  run((done) => done());
});
