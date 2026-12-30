





























declare const n: number;
Math.abs(n);

declare const loose: any;
declare function accept(value: unknown): void;
accept(loose);
declare const handler: any;
handler.run(loose);





















// a rest or a plain array of `any` takes an `any` element
declare const message: any;
const events: any[] = [];
events.push(message);
function count(root: any) {}
count(message);
function log(...args: any[]) {}
log(1, message);
function expect<T>(actual: T) {}
expect(message);
function pick(x: number): void;
function pick(x: any): void;
function pick(x: any) {}
pick(message);
class Cell<T> { list: T[] = []; fill(a: any) { this.list.push(a); } }
declare const some: any[];
function two(x: number, y: number) {}
two(...some, message);
import { run } from "./elsewhere";
run(message);
// a type parameter of a generic arrow field takes an `any` value
class Pair {
    static join = <Halves extends unknown[]>(halves: Halves): Pair => { return new Pair(); };
    static take(list: any) { this.join(list); }
}
Pair.join(message);
// a `this` parameter types the receiver: the argument belongs to the parameter after it
function onEvent(this: Window, detail: any) {}
onEvent(message);

// with `strictBindCallApply` on, what `call` gives is not known
declare function half(a: number): number;
Math.abs(half.call(null, 1));
