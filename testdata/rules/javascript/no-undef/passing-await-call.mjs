const first = await (globalThis.flag ? Promise.resolve(1) : Promise.resolve(2)).then((v) => v);
const second = await (globalThis.flag, Promise.resolve(3));
export { first, second };
