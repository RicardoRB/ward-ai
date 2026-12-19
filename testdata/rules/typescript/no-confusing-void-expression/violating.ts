declare function log(message: string): void;
declare function consume(value: unknown): void;
const result = log("a");
let holder: unknown;
holder = log("b");
consume(log("c"));
const handler = () => log("d");
const box = { value: log("e") };
