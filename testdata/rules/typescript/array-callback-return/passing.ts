[1].map((x) => x + 1);
[1].forEach((x) => { f(x); });
[1].filter(function (x) { return x; });
[1].map(async (x) => { await f(x); });
[1].map(async function (x) { await f(x); });
[1].map(async (x) => { if (x) { return x; } });
Promise.all([1].map(async (x) => { await Promise.resolve(x); }));
