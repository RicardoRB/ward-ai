function f(a: unknown): number {
  if (typeof a === "string") {
    return 1;
  }
  if ("object" !== typeof a) {
    return 2;
  }
  return typeof a === "undefined" ? 3 : 4;
}
// if (typeof a === "strnig") {
const quoted1032 = "if (typeof a === \"strnig\") {";
const templated1032 = `if (typeof a === "strnig") {`; // ward #1032
