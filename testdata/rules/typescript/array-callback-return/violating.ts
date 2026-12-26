declare const xs: number[];
[1].map(function (x) { if (x) { return x; } });
[1].filter((x) => { if (x) return; return 1; });
[1].forEach((x) => x);
[1].map((x) => { return; });
[1].map((x) => { x; });
xs.map((x) => { try { if (c) return x; } finally { done(); } });
xs.map((x) => { try { return x; } catch { log(); } });
xs.map((x) => { try { risky(); } finally { done(); } });
xs.map((x) => { try { try { risky(); } finally { one(); } return x; } catch { log(); } });
xs.map((x) => { try { risky(); } finally { done(); } log(); });
xs.map((x) => { try { return a(x); } catch (e) { log(e); } finally { done(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } if (x) { return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } if (x) { return 1; } else { f(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } if (x) { f(); } else { return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } if (x) return 1; else f(); });
xs.map((x) => { try { a(); } catch (e) { b(); } if (x) { return 1; } else if (y) { return 2; } else { f(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } l: { if (x) { break l; } return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } l: while (true) { for (;;) { break l; } } });
xs.map((x) => { try { a(); } catch (e) { b(); } while (true) { if (x) { break; } } });
xs.map((x) => { try { a(); } catch (e) { b(); } while (true) break; });
xs.map((x) => { try { a(); } catch (e) { b(); } while (x) { return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } while (false) { f(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: return 1; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: return 1; default: f(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: break; default: return 2; } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: return 1; default: return 2; case 2: f(); } });
xs.map((x) => { try { return 1; } catch (e) { f(); } });
xs.map((x) => { try { f(); } catch (e) { return 1; } });
xs.map((x) => { try { f(); } finally { g(); } });
xs.map((x) => { try { return 1; } catch (e) { f(); } finally { g(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } { f(); } });
xs.map(function (x) { try { a(); } catch (e) { b(); } });
xs.map(function (x) { try { return x; } catch (e) { b(); } });
xs.map((x) => { try { a(); } catch (e) { b(); } switch (x) { case 1: return 1; case 2: break; default: return 3; } });
xs.map((x) => { while (true) { if (x) { break; } } });
xs.map((x) => { do { if (x) { break; } return x; } while (true); });
xs.map((x) => { out: while (true) { for (;;) { break out; } } });
xs.map((x) => { try { out: while (true) { for (;;) { break out; } } } finally { done(); } });
xs.map((x) => { try { do { if (x) { break; } return x; } while (true); } finally { done(); } });
xs.map((x) => { while (1) { if (x) { break; } } });
const made = Array.from({ length: 2 });
made.map((x) => {});
new Array(3).filter((x) => {});
Array.of(1).every((x) => {});
Object.keys(o).map((key) => {});
"a,b".split(",").map((part) => {});
[1].slice().concat(2).map((x) => {});
(made).sort((a, b) => {});
function rest(...all) { all.map((x) => {}); }
new Uint8Array(2).map((x) => {});
function written(a: string[], b: readonly string[], c: Array<string>, d: string[] | undefined) {
  a.map((x) => {});
  b.filter((x) => {});
  c.some((x) => {});
  (d!).map((x) => {});
}
class Held { private items: string[] = []; constructor(private more: number[]) { more.map((x) => {}); }
  run() { this.items.map((x) => {}); this.more.find((x) => {}); } }
(data as string[]).map((x) => {});
const fixed = [1] as const; fixed.map((x) => {});
loaded.map((x) => {});
maybe.filter((x) => {});
pair.every((x) => {});
let grown = []; grown.push(1); grown.map((x) => {});
var old = [1]; old.filter((x) => {});
class Outer { items: string[] = []; inner = class { run() { this.kept.map((x) => {}); } kept: number[] = []; }; run() { this.items.map((x) => {}); } }

export const listed = (given: string | string[]) =>
  (Array.isArray(given) ? given : [given]).map((entry) => {
    if (entry) {
      return entry.length;
    }
  });
