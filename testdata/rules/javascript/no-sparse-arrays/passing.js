const values = [1, undefined, 3];
// const values = [1, , 3];
const quoted1032 = "const values = [1, , 3];";
const templated1032 = `const values = [1, , 3];`; // ward #1032
[, second] = pair;
const [, third] = pair;
export const rows = Object.entries({a: [1, 2]}).map(([key, [, value]]) => [key, value]);
export function pick([name, [, size]]) { return [name, size]; }
export const fn = ({items: [, second]}) => second;
