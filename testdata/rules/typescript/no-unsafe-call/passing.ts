





























declare const g: () => void;
g();

// with `strictBindCallApply` on, what `bind` gives is not known
declare function add(a: number): number;
const bound = add.bind(null);
bound(1);
