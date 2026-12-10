// @flow
declare function helper(x: number): number;
declare var __FLAG__: boolean;
declare class Foo { m(): void }
declare module.exports: { r: number };
declare export function later(): void;
export const r = helper(1) + (__FLAG__ ? 1 : 0);
export const f = new Foo();
