const ok = { value: 1 };
// const thenable = { then: () => 1 };
const quoted1032 = "const thenable = { then: () => 1 };";
const templated1032 = `const thenable = { then: () => 1 };`; // ward #1032
export const schema = { if: { type: "string" }, then: { type: "number" }, else: { type: "null" } };
export const labels = { then: ["a", "b"] };
export const word = { then: "later" };
