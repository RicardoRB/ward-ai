function h(a: number, b: boolean): number {
  while (true) {
    a--;
    if (a < 0) break;
  }
  if (b) {
    return a;
  }
  return b ? a : 0;
}
// if (true) {
const quoted1032 = "if (true) {";
const templated1032 = `if (true) {`; // ward #1032
