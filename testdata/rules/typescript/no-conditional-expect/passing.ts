// if (a) { expect(a).toBe(1); } in a comment
const note = "if (a) { expect(a).toBe(1); }";
it("checks", () => {
  expect(value).toBe(1);
});
if (enabled) {
  it("checks when enabled", () => {
    expect(value).toBe(2);
  });
}
