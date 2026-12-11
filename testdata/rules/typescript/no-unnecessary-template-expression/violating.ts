
const a = `prefix ${'fixed'} suffix`;
const b = `count ${3}`;
declare function mark(strings: TemplateStringsArray, ...values: unknown[]): string;
export const inner = mark`outer ${`inner ${'x'}`}`;
