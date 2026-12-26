const first = await (missing ? Promise.resolve(1) : Promise.resolve(2)).then((v) => v);
export { first };
