// @flow
declare var VERSION: string;
declare let mutable: number;
declare const FIXED: boolean;
declare function parse(input: string): { ok: boolean };
declare function noSemicolon(x: number): number
declare class Widget extends Base {
  size: number;
  render(): void;
}
declare interface Options { debug: boolean }
declare type Alias = number;
declare opaque type Hidden;
declare module 'external' {
  declare module.exports: { run(): void };
}
declare module.exports: { value: number };
declare export function util(x: string): void;
declare export default class Main {}
declare export var shared: number;
const real = 1;
