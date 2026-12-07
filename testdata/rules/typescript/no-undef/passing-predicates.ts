declare const __DEV__: boolean;

interface Token { kind: string }
interface Identifier extends Token { name: string }
type Guard = (token: Token) => token is Identifier;
interface Api {
  isNode(node: Token): node is Identifier;
  check(value: unknown): asserts value;
}
declare function isThing(thing: unknown): thing is Token;
export abstract class Visitor {
  abstract matches(candidate: Token): candidate is Identifier;
  static present<T>(item: T | undefined): item is T { return item !== undefined; }
}
export function isId(t: Token): t is Identifier { return __DEV__ && t.kind === 'id'; }
export const guards: { guard: Guard; api?: Api } = { guard: isId };

declare module 'lib' {
  interface Extra { token: Token }
}
