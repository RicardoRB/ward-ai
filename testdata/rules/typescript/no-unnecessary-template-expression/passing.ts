
const a = `prefix ${name} suffix`;
const b = `count ${items.length}`;
const c = `plain text`;
// const x = `a ${'b'}`;
const text = "`a ${'b'}`";
declare function tag(strings: TemplateStringsArray, ...values: unknown[]): string;
export const table = tag`row ${'cell'} and ${42}`;
