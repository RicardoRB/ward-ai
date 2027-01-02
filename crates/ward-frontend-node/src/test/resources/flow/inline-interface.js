// @flow
type Root = interface extends Element { extra?: number };
type Both = interface extends A, B<C> { go(): void };
type Plain = interface { run(): void };
function use(x: interface extends Base { id: number }): void {}
