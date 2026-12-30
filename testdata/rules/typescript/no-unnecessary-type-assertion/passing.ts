





























declare const n: number;
const m = (n) as string;

declare const u: unknown;
const v = u as number;
























// a type that the facts infer through a body is no declared result
declare function overloaded(value: unknown): Widget;
const a = overloaded(1) as any;
const b = (overloaded(2)) as any;
async function later() { return (await load()) as unknown; }
class Foo {}
const c = new Foo() as any;
const d = "a" as string;
const e = [1] as const;
let f: string | number = 1;
const g = f as string;
declare let h: unknown;
if (typeof h === "string") { const i = h as unknown; }
const j: Base = make();
if (j instanceof Derived) { const k = j as Base; }
const l = some as any as number;
