describe("suite", () => {
  beforeEach(() => {
    setup();
  });
  afterEach(() => {
    cleanup();
  });
  describe("inner", () => {
    beforeEach(() => {});
  });
});
// beforeEach(() => {});
// beforeEach(() => {});
const text = "beforeEach(() => {}); beforeEach(() => {});";
