/* @flow strict */
type Id = string;
type Point = { x: number, y: number };
type Handler = (event: Event, count: number) => void;
type Pair<A, B = A> = [A, B];
type Bounded<T: Object = {}> = { value: T };
opaque type Token = string;
opaque type Secret: string = string;
export type Name = string;
export opaque type Handle: number = number;
export type { Point as P };
interface Shape {
  area(): number;
  +name: string;
}
export interface Named extends Shape {
  rename(next: string): void;
}
type Variant<+Out, -In> = (In) => Out;
const value = 1;
