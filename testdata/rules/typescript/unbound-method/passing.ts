





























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
