const a = "single line";
const b = `value ${a}`;
const c = "first\nsecond";
const d = String.raw`first
second`;
// const e = `first
// second`;
const f = "`first second`";
expect(result.error).toMatchInlineSnapshot(`
  [Error: first
  second]
`);
expect(() => run()).toThrowErrorMatchingInlineSnapshot(`
  [Error: first
  second]
`);
