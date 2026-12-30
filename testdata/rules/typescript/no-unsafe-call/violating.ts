declare const f: any;
f();
// with `strictBindCallApply` off, what `bind` gives is `any`
declare function add(a: number): number;
const bound = add.bind(null);
bound(1);
