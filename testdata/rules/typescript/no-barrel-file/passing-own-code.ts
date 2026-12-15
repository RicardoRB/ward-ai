export * from './a';
export { b } from './b';
export const jsxEscape = (value: string): string => value.replace('<', '&lt;');
export function jsxAttr(name: string): string {
  return name;
}
