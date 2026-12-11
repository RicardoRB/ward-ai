const obj = {a: 1};
const list = [1];
const {a} = obj;
const [first] = list;
const empty = {};
const none = [];
function f({b}) {}
function g([c]) {}
// const {} = obj;
const quoted1032 = "const {} = obj;";
const templated1032 = `const {} = obj;`; // ward #1032
