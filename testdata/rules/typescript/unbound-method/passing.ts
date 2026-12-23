





























declare const counter: { label: string; reset(): void };
const text = counter.label;
counter.reset();
declare const host: { label: string; reset?(): void };
host.reset?.('x');
host.reset?.('x')?.toString();
host.reset?.();
const kept = counter.reset.bind(counter);
expect(counter.reset).toBe(1);
counter.reset = kept;
const tagged = (counter.reset as { tag?: unknown }).tag !== undefined;
declare const db: { query<T>(strings: TemplateStringsArray): Promise<T> };
const both = await Promise.all([db.query<Array<number>>`SELECT 1`]);
declare const deps: { store: { remove?(id: string): void } };
if (deps.store.remove) { deps.store.remove('a'); }
if (!deps.store.remove) { throw new Error('none'); }
const present = deps.store.remove && 1;
const isFunction = typeof deps.store.remove === 'function';
declare const api: { connect(): void; name: string };
const ready = Boolean(api.connect);
const missing = !api.connect;
const both = !!api.connect;
const absent = api.connect === undefined;
const notNull = api.connect !== null;
const loose = api.connect == null;
const present = null != api.connect;
if (api.connect) { log(1); }
const pick = api.connect ? 1 : 2;
const chosen = Boolean(api.connect && api.name);
if (api.name || api.connect) { log(2); }
if (flag && api.connect) { log(3); }
const viaCast = (api.connect as unknown) === undefined;
while (api.connect) { break; }
const guarded = api.connect && flag;
const wrapped = !(api.name || api.connect);
const checked = typeof api.connect === "function";
if (!(flag && api.connect)) { log(4); }
if (api.connect!) { log(5); }
const nonNull = (api.connect!) === undefined;
const leftUndefined = undefined === api.connect;
const leftNull = null !== api.connect;
const wrappedNull = api.connect != (null);
const strictNull = api.connect !== null;
const looseUndefined = api.connect != undefined;
const castBoolean = Boolean((api.connect as unknown));
const negated = Boolean(!api.connect);
const either = Boolean(api.connect || flag);
if (api.connect || flag) { log(7); }
if (!!api.connect) { log(8); }
const asNullish = (api.connect as unknown) == null;
api.connect!.call(api);
api.connect!.bind(api);
