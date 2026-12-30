





























declare const p: { name: string };
const y = p.name;

// with `strictBindCallApply` on, what `call` gives is not known
declare const twice: (a: number) => number;
const size = twice.call(null, 1).length;
