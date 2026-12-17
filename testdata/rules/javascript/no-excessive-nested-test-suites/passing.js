describe("one", () => {
  describe("two", () => {
    describe("three", () => {
      describe("four", () => {
        describe("five", () => {
          it("works", () => {});
        });
      });
    });
  });
});
describe("other", () => {
  describe("two", () => {});
});
// describe("a", () => { describe("b", () => { describe("c", () => { describe("d", () => { describe("e", () => { describe("f", () => {}); }); }); }); }); });
const text = 'describe("a", () => { describe("b", () => { describe("c", () => { describe("d", () => { describe("e", () => { describe("f", () => {}); }); }); }); }); });';
