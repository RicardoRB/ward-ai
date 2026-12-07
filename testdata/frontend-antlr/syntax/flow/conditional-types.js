// @flow
type Unwrap<T> = T extends null | void ? empty : T;
type Elem<T> = T extends Array<infer U> ? U : empty;
type Chain<T> = T extends string ? 'str' : T extends number ? 'num' : empty;
function first<T: {}>(x: Unwrap<T>): T { return x; }
function second<T extends {}>(x: T): T { return x; }
