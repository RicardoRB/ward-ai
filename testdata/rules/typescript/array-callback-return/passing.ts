declare const xs: number[];
[1].map((x) => x + 1);
[1].forEach((x) => { f(x); });
[1].filter(function (x) { return x; });
[1].map(async (x) => { await f(x); });
[1].map(async function (x) { await f(x); });
[1].map(async (x) => { if (x) { return x; } });
Promise.all([1].map(async (x) => { await Promise.resolve(x); }));
xs.flatMap((x) => { try { return [x]; } finally { done(); } });
xs.map((x) => { try { return a(x); } catch { return b; } });
xs.map((x) => { try { return a(x); } catch (e) { throw e; } finally { done(); } });
xs.map((x) => { try { risky(); } finally { done(); } return x; });
xs.map((x) => { try { try { return a(x); } finally { one(); } } finally { two(); } });
xs.map((x) => { try { risky(); } finally { return x; } });
xs.map((x) => { try { return a(x); } catch (e) { log(e); } finally { return x; } });
xs.map((x) => { try { return a(x); } catch (e) { return b; } finally { done(); } });
xs.map((x) => { try { return a(x); } finally { done(); } });
xs.map((x) => { switch (x) { case 1: try { return 1; } finally { done(); } default: return 2; } });
xs.map((x) => { try { if (x) { return 1; } else { return 2; } } finally { done(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } if (x) { return 1; } else { return 2; } });
xs.map((x) => { try { a(); } catch (e) { b(); } if (x) return 1; else if (y) return 2; else return 3; });
xs.map((x) => { try { a(); } catch (e) { b(); } if (x) { return 1; } else { throw e; } });
xs.map((x) => { try { a(); } catch (e) { b(); } l: { return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } l: while (true) { f(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } l: while (true) { g(function () { for (;;) { break; } }); } });
xs.map((x) => { try { a(); } catch (e) { b(); } while (true) { f(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } while (true) { for (;;) { break; } } });
xs.map((x) => { try { a(); } catch (e) { b(); } while (true) { switch (y) { case 1: break; } } });
xs.map((x) => { try { a(); } catch (e) { b(); } while (true) { g(function () { l: { break l; } }); } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: f(); default: return 2; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { default: return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: return 1; default: return 2; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: for (;;) { break; } return 1; default: return 2; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: switch (y) { case 2: break; } return 1; default: return 2; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: return 1; default: throw e; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: return 1; default: continue; } });
xs.map((x) => { try { a(); } catch (e) { b(); } { return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } { f(); } return 1; });
xs.map((x) => { try { return 1; } catch (e) { return 2; } finally { f(); } });
xs.map((x) => { try { return 1; } finally { f(); } });
xs.map((x) => { try { f(); } catch (e) { throw e; } finally { return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } return 1; });
xs.map((x) => { try { a(); } catch (e) { b(); } throw e; });
xs.map(function (x) { try { a(); } catch (e) { b(); } return x; });
xs.map(function (x) { try { return x; } catch (e) { return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } l: { return 1; g(function () { for (;;) { break; } }); } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { default: f(); case 1: return 1; case 2: return 2; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: while (true) { break; } return 1; default: return 2; } });
xs.map((x) => { try { return 1; } catch (e) { f(); } finally { return 2; } });
xs.map((x) => { try { a(); } catch (e) { b(); } { f(); } return 1; { f(); } });
xs.map(function (x) { return x; });
xs.map((x) => { do { return 1; } while (x); });
xs.map((x) => { for (;;) { return 1; } });
xs.map((x) => { l: for (;;) { return 1; } });
xs.map((x) => { g(() => { try { a(); } catch (e) { b(); } }); do { return 1; } while (x); });

xs.map((x) => { while (true) { if (read() > x) { return x; } } });
xs.map((x) => { do { if (read() > x) { return x; } } while (true); });
xs.map((x) => { for (;true;) { if (read() > x) { return x; } } });
xs.map((x) => { while (true) { for (const y of x) { if (y) { break; } return y; } } });
xs.map((x) => { while (true) { switch (read()) { case x: break; default: return x; } } });
xs.map((x) => { try { while (true) { if (read() > x) { return x; } } } finally { done(); } });
xs.map((x) => { try { do { if (read() > x) { return x; } } while (true); } finally { done(); } });
xs.map((x) => { try { for (;;) { if (read() > x) { return x; } } } finally { done(); } });
xs.map((x) => { try { out: while (true) { for (;;) { if (x) { break; } return x; } } } finally { done(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } for (;;) { return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } do { return 1; } while (true); });
xs.map((x) => { l: while (true) { for (;;) { break; } } });
xs.map((x) => { while (1) { if (read() > x) { return x; } } });
xs.map((x) => { do { if (read() > x) { return x; } } while (1); });
xs.map((x) => { for (;1;) { if (read() > x) { return x; } } });
xs.map((x) => { try { while (1) { if (read() > x) { return x; } } } finally { done(); } });
const Box = { map: (f) => f };
Box.map((n) => { if (n > 1) return; return n; });
import { Option } from "./option.js";
Option.map((n) => { if (n > 1) return n; });
class Stream { map(f) { return f; } filter(f) { return f; } }
new Stream().map((x) => {});
const stream = new Stream(); stream.filter((x) => { if (x) return true; });
function unknown(list) { list.map((x) => {}); list.sort((a, b) => {}); }
load().map((x) => {});
let later = []; later = other; later.map((x) => {});
class Keeper { run() { this.items.map((x) => {}); } }
const { entries } = shape; entries.map((x) => {});
function shadows() { const xs = Box; xs.map((x) => {}); }
"text".slice(1).map((x) => {});
function typed(a: Stream, b: string[] | Stream, c: () => string[], d: Iterable<string>) {
  a.map((x) => {}); b.map((x) => {}); c.map((x) => {}); d.map((x) => {});
}
(data as Stream).map((x) => {});
var again = []; var again = other; again.map((x) => {});
let either = []; either ||= other; either.map((x) => {});
let spread = []; [spread] = other; spread.map((x) => {});
class ByMethod { items: Stream; add(items: string[]) {} run() { this.items.map((x) => {}); } }
class ByNested { items: Stream; make() { return class { items: string[] = []; }; } run() { this.items.map((x) => {}); } }
class ByInner { make() { class Inner { constructor(private items: string[]) {} } } run() { this.items.map((x) => {}); } }
class ByPlain { items: Stream; constructor(items: string[]) {} run() { this.items.map((x) => {}); } }
function defaulted(list = []) { list.map((x) => {}); }

export const chosen = (given: any, other: any) =>
  (Array.isArray(other) ? given : [given]).map((entry: any) => {
    if (entry) {
      return entry.length;
    }
  });
