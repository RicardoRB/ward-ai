declare const o: any;
const x = o.name;
// with `strictBindCallApply` off, what `call` gives is `any`
declare const twice: (a: number) => number;
const size = twice.call(null, 1).length;
