export namespace util {
  type Same<T, U> = T extends U ? true : false;

  export type isAny<T> = 0 extends 1 & T ? true : false;
  export const assertEqual = <A, B>(_: Same<A, B>): void => {};
  export function arrayToEnum<T extends string>(items: T[]): { [K in T]: K } {
    const result: Record<string, string> = {};
    for (const item of items) result[item] = item;
    return result as { [K in T]: K };
  }
}

export const Kinds: {
  string: "string";
  number: "number";
} = util.arrayToEnum(["string", "number"]);
