export const manifest = require("./package.json");

export function load(require: (name: string) => unknown) {
  return require("fs");
}
