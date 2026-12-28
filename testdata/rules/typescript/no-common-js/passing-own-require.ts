import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
export const manifest = require("./package.json");

export function load(require: (name: string) => unknown) {
  return require("fs");
}
