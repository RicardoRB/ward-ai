// @flow
export const scale =
  (min: number, max: number): ((value: number, fallback: number) => number) =>
  (value: number, fallback: number) =>
    value > max ? fallback : min;
export const pair = (a: string): ((b: string) => string) => (b: string) => a + b;
const third = (a: number): (() => void) => () => a;
