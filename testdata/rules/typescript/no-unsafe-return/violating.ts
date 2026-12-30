declare const v: any;
function f(): string {
  return v;
}
// with `strictBindCallApply` off, what `apply` gives is `any`
declare function join(a: string): string;
function joined(): string {
  return join.apply(null, ['a']);
}
