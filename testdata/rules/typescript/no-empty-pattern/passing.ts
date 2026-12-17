declare const obj: {a: number};
declare const list: number[];
const {a} = obj;
const [first] = list;
const empty = {};
const none: number[] = [];
function f({b}: {b: number}): void {}
function g([c]: number[]): void {}
// const {} = obj;
const quoted1032 = "const {} = obj;";
const templated1032 = `const {} = obj;`; // ward #1032
