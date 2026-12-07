declare const counter: { label: string; reset(): void };
const bound = counter.reset;
counter.reset();
declare const host: { label: string; reset?(): void };
const g = host.reset;
