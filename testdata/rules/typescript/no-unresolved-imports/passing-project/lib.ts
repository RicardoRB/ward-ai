const source = { destructured: 1 };
const inner = 2;
export const declared = 1;
export { inner as listed, inner as renamed };
export const { destructured } = source;
export const first = 1, second = 2;
export function* generated() {}
export { forwarded } from './elsewhere';
export type { infer } from './elsewhere';
