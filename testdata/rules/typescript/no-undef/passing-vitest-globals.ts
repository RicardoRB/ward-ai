describe("cookie", () => {
  it("fails through the global assert", () => {
    const header: string | null = null;
    if (!header) {
      assert.fail("invalid header");
    }
    chai.expect(1).to.equal(1);
  });
});
