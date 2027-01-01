export const x = 1;
declare module "foo" {
  export const y: number;
}

export interface Contract<T> {
  readonly value: T;
}

export declare namespace Contract {
  export interface Props<T> {
    readonly value: T;
  }
  export type Output<T> = T;
}

export namespace JSX {
  export type Element = string;
  export interface IntrinsicElements {
    [tag: string]: object;
  }
}

export type Token<A = unknown> = { readonly value: A };
export declare namespace Token {
  export interface Props<A = unknown> {
    readonly value: A;
  }
  export {};
}
declare global {
  namespace Runtime {
    interface Environment {
      readonly mode: string;
    }
  }
}
