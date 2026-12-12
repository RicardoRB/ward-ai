function f(n: number): void {
  for (let i = 0; i < n; i++) {}
  for (let j = n; j > 0; j--) {}
  for (let k = 0; k <= n; k += 2) {}
  for (;;) {
    break;
  }
}
// for (let i = 0; i < n; i--) {}
const quoted1032 = "for (let i = 0; i < n; i--) {}";
const templated1032 = `for (let i = 0; i < n; i--) {}`; // ward #1032
