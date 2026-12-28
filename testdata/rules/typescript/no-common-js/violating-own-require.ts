export const manifest = require("./package.json");

export function load(require: (name: string) => unknown) {
  return require("fs");
}

declare const require: any;
declare var require: any;
declare let require: any;
declare function require(id: string): any;
export const other = require("./other.json");
