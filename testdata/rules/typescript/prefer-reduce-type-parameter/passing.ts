// items.reduce(f, {} as T) in a comment
const note = "items.reduce(f, {} as T)";
const a = items.reduce<Record<string, number>>((acc, item) => acc, {});
const b = items.reduce((acc, item) => acc + item, 0);
