// @flow
function g<T extends {}>(x: T): T { return x; }
function h<T: {}>(x: T): T { return x; }
function d<T = string, U extends Foo = Bar>(a: T, b: U): void {}
function v<+T, -U extends Object>(a: T): void {}
const arrow = <T extends Mixed>(x: T): T => x;
class Box<T extends {}> { value: T; }
type Pair<A extends Foo, B = A> = {a: A, b: B};
declare function make<T extends {}>(x: T): T;
