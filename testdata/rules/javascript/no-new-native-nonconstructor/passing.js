const s = Symbol("id");
// const s = new Symbol("id");
const quoted1032 = "const s = new Symbol(\"id\");";
const templated1032 = `const s = new Symbol("id");`; // ward #1032
function shadowed(Symbol, BigInt) {
  return [new Symbol("a"), new BigInt(1)];
}
