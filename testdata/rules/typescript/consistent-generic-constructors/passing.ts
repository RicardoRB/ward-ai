// const first: Map<string, number> = new Map(); in a comment
const text = "const first: Map<string, number> = new Map();";
const first = new Map<string, number>();
const second: Map<string, number> = new Map<string, number>();
const third: Map<string, number> = makeMap();
const fourth: Other<string> = new Map();
const fifth: Map<string, number> = new Map<string, number>([["a", 1]]);
