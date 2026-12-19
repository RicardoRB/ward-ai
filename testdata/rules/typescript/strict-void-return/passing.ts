




declare function each(items: number[], callback: (item: number) => void): void;
declare function visit(items: number[], callback: (item: number) => unknown): void;
declare const values: number[];
each(values, (n: number) => { n.toFixed(0); });
each(values, async (n: number) => { await n; });
visit(values, (n: number) => n * 2);
each(values, (n: number) => { return; });
