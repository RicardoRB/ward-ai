const fit = (width, max) => Math.min(width, max);
fit(100, 10);
fdescribe(1);
const run = (items) => items.map((item) => fit(item, 3));
run([1]);
