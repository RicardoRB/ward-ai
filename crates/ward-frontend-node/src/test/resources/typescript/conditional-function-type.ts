export type R<T> = T extends (a: string) => number ? 1 : 2;
export type P<T> = T extends new (a: string) => infer U ? U : never;
export type Q<T> = T extends <U>(a: U) => void ? 1 : 2;
