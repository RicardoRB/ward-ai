




















































































































































// with no facts, the file's own declarations decide
declare const a: any;
function take(n: number) {}
take(a);
interface Options { id: string }
function configure(options: Options) {}
configure({} as any);
function all(...ids: number[]) {}
all(1, a);
function both(x: number, y: number) {}
both(...a);
type Label = { note?: string };
class Crate {
    static pack = <Goods extends unknown[]>(goods: Goods, label?: Label): Crate => { return new Crate(); };
    static both() { this.pack([], a); }
}
Crate.pack([], a);
function onClick(this: Window, count: number) {}
onClick(a);
