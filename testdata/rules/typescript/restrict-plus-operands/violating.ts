declare const o: { a: number };
const s = (o) + 1;
declare const mix: number | string;
const bad = (mix) + 1;
declare const holder: { a: number };
const bad2 = (holder) + (" | tail");
