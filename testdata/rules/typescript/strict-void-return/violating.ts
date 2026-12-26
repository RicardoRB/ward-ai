declare function each(items: number[], callback: (item: number) => void): void;
declare const values: number[];
each(values, (n: number) => n * 2);
each(values, function (n: number) { return n + 1; });
each(values, (n: number) => { return n.toFixed(0); });
