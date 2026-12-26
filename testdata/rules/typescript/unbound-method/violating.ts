declare const counter: { label: string; reset(): void };
const bound = counter.reset;
counter.reset();
declare const host: { label: string; reset?(): void };
const g = host.reset;
declare const deps: { store: { remove?(id: string): void } };
register(deps.store.remove);
declare const api: { connect(): void; name: string };
const f = api.connect;
items.map(api.connect);
setTimeout(api.connect);
function take() { return api.connect; }
const g = flag && api.connect;
const h = flag || api.connect;
const k = Boolean(api.connect) && api.connect;
const m = api.connect || fallback;
const n = api.connect ?? fallback;
const w = api.connect === other;
if ((api.connect, 1)) { log(4); }
if (api.connect + 1) { log(5); }
if (api.connect++) { log(6); }
if ([api.connect]) { log(7); }
