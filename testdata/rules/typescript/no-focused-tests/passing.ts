describe("suite", () => {});
it("case", () => {});
// describe.only("suite", () => {});
const quoted1032 = "describe.only(\"suite\", () => {});";
const templated1032 = `describe.only("suite", () => {});`; // ward #1032
describe.only`suite`;
