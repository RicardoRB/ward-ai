export function twoFlags(first: boolean, second: boolean): string {
  return first ? "a" : second ? "b" : "c";
}
twoFlags(true, false);

export function stored(flag: boolean): boolean {
  return flag;
}
stored(true);

export function passedOn(flag: boolean): void {
  console.log(flag);
}
passedOn(true);

export function compared(flag: boolean): string {
  return flag === true ? "yes" : "no";
}
compared(true);

export function combined(flag: boolean, other: number): string {
  if (flag && other > 1) {
    return "both";
  }
  return "no";
}
combined(true, 2);

export function looped(flag: boolean): void {
  while (flag) {
    flag = false;
  }
}
looped(true);

export function unused(flag: boolean): void {
  console.log("unused");
}
unused(true);

export function alsoTested(flag: boolean): string {
  if (flag) {
    return "a";
  }
  return flag ? "b" : "c";
}
alsoTested(variable());

function notExported(flag: boolean): void {
  if (flag) {
    console.log("x");
  }
}
notExported(true);

export function never(flag: boolean): void {
  if (flag) {
    console.log("x");
  }
}
never(variable());

export function otherPosition(count: number, flag: boolean): void {
  if (flag) {
    console.log(count);
  }
}
otherPosition(true as unknown as number, variable());

export function maybe(flag: boolean | undefined): void {
  if (flag) {
    console.log("x");
  }
}
maybe(true);

export function overload(flag: boolean): void;
export function overload(flag: boolean, extra: number): void;
export function overload(flag: boolean, extra?: number): void {
  if (flag) {
    console.log(extra);
  }
}
overload(true);

export declare function ambient(flag: boolean): void;
ambient(true);

export class Box {
  #hidden(flag: boolean): void {
    if (flag) {
      console.log("x");
    }
  }

  private secret(flag: boolean): void {
    if (flag) {
      console.log("x");
    }
  }

  set open(value: boolean) {
    if (value) {
      console.log("x");
    }
  }

  constructor(flag: boolean) {
    if (flag) {
      console.log("x");
    }
  }

  abstractLike(flag: boolean): void;
  abstractLike(flag: boolean, extra?: number): void {
    if (flag) {
      console.log(extra);
    }
  }

  start(): void {
    this.#hidden(true);
    this.secret(true);
    this.abstractLike(true);
    new Box(true);
  }
}

export abstract class Base {
  abstract run(flag: boolean): void;
}

export function viaDestructuring({ flag }: { flag: boolean }): void {
  if (flag) {
    console.log("x");
  }
}
viaDestructuring({ flag: true });

const text = "never(true) and tested(false)";
// a call such as never(true) in a comment does not count
export function tested(flag: boolean): void {
  if (flag) {
    console.log(text);
  }
}
tested(variable());
declare function variable(): boolean;

const hidden = (flag: boolean): string => (flag ? "a" : "b");
hidden(true);

export const storedArrow = (flag: boolean): boolean => flag;
storedArrow(true);

export const unpassed = (flag: boolean): string => (flag ? "a" : "b");
unpassed(variable());

export function outer(): void {
  const inner = (flag: boolean): string => (flag ? "a" : "b");
  inner(true);
}

export { hidden as reexported } from "./elsewhere";

type Handler = (flag: boolean) => string;
export const annotatedArrow: Handler = (flag: boolean) => (flag ? "a" : "b");
annotatedArrow(true);

export const annotatedExpression: Handler = function (flag: boolean) {
  return flag ? "a" : "b";
};
annotatedExpression(true);

export const satisfied = ((flag: boolean) => (flag ? "a" : "b")) satisfies Handler;
satisfied(true);

export const asserted = ((flag: boolean) => (flag ? "a" : "b")) as Handler;
asserted(true);

export const bare = function (flag: boolean) {
  return flag ? "a" : "b";
} as Handler;
bare(true);
