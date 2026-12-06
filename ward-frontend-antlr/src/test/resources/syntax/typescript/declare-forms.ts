declare type Color = "red" | "green";
declare type Leading =
  // a comment between the equals sign and the first member
  | "red"
  | "green";
declare type Box<T = unknown> = { value: T };
declare type Pair<A, B extends A> = [A, B];
export declare type Shade = Color | "blue";
declare interface Options {
  readonly name: string;
}
export declare interface Named {
  id: number;
}
declare enum Direction {
  Up,
  Down,
}
declare const enum Level {
  Low = 1,
  High = 2,
}
declare namespace Tools {
  type Mode = "fast" | "slow";
  function run(mode: Mode): void;
}
declare module "virtual-module" {
  export type Id = string;
}
declare global {
  type GlobalAlias = number;
}
declare type Fn = (value: Color) => Shade;

export const color: Color = "red";
export const boxed: Box<number> = { value: 1 };
const type = 1;
export const kind = type + 1;
