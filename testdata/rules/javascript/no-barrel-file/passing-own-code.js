export * from './a';
export { b } from './b';
export const jsxEscape = (value) => value.replace('<', '&lt;');
export function jsxAttr(name) {
  return name;
}
