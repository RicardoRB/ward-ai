interface Shape { area: number; }
// interface Empty {}
const quoted1032 = "interface Empty {}";
const templated1032 = `interface Empty {}`; // ward #1032
interface Left { a: number }
interface Right { b: number }
interface Both extends Left, Right {}
interface Single extends Root {}
interface Narrow extends Root {}
