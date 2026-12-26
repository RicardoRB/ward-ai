const values = [1, undefined, 3];

export const [, second] = [1, 2];
export const [head, , tail] = [1, 2, 3];
export const pairs = Object.entries({a: 1}).filter(([, value]) => value !== undefined);
// const values = [1, , 3];
const quoted1032 = "const values = [1, , 3];";
const templated1032 = `const values = [1, , 3];`; // ward #1032
export const nested = [[[1, 2]]].map(([[, route]]) => route);
export const [[, inner]] = [[1, 2]];
function pick([[, deep]]: number[][]): number { return deep; }
export const rows = Object.entries({a: [1, 2]}).map(([key, [, value]]) => [key, value]);
export function pick2([name, [, size]]: [string, number[]]) { return [name, size]; }
export const fn2 = ({items: [, second]}: {items: number[]}) => second;
