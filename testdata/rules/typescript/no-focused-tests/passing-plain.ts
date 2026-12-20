const fit = (width: number, max: number) => Math.min(width, max);
fit(100, 10);
fdescribe(1);
const run = (items: number[]) => items.map((item) => fit(item, 3));
run([1]);
