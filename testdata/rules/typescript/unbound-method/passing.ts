





























declare const counter: { label: string; reset(): void };
const text = counter.label;
counter.reset();
declare const host: { label: string; reset?(): void };
host.reset?.('x');
host.reset?.('x')?.toString();
host.reset?.();
