declare const a: any;
Math.abs(a);
// with `strictBindCallApply` off, what `call` gives is `any`
declare function half(a: number): number;
Math.abs(half.call(null, 1));
