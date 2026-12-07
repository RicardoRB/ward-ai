import fs = require("fs");
import path = require('node:path');
import Alias = Outer.Inner;
export import Exported = require("./exported");
namespace Outer {
  export namespace Inner {}
  import nested = require("os");
}
export function read(name: string): string {
  return fs.readFileSync(path.join(name), "utf8");
}
