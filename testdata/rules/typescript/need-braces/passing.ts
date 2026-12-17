export function sign(x: number): number {
  if (x < 0) {
    return -1;
  } else if (x > 0) {
    return 1;
  }
  return 0;
}
// if (x < 0) return -1;
const quoted1032 = "if (x < 0) return -1;";
const templated1032 = `if (x < 0) return -1;`; // ward #1032
