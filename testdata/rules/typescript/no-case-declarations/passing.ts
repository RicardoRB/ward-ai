function f(x: number): number {
  switch (x) {
    case 1: {
      let a = 1;
      return a;
    }
    case 2:
      var b = 2;
      return b;
    default: {
      class K {}
      return 0;
    }
  }
}
// let a = 1;
const quoted1032 = "let a = 1;";
const templated1032 = `let a = 1;`; // ward #1032
