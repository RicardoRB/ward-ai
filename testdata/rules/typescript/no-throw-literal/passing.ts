function f() {
  throw new Error("oops");
}
// throw "oops";
const quoted1032 = "throw \"oops\";";
const templated1032 = `throw "oops";`; // ward #1032
