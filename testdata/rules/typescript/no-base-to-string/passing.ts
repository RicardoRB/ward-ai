





























declare const tagged: { x: number; toString(): string };
const text = `${tagged}`;
const label = String(tagged);
const same = tagged.toString();
declare const arrow: { toString: () => string };
const shown = `${arrow}`;
declare function tag(parts: TemplateStringsArray, ...values: unknown[]): string;
declare const plain: { x: number };
const sent = tag`a ${plain} b`;
