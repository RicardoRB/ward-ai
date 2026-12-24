const type = 1;
export { button, type };
export { type as kind };
export * from "./table.json" with {
  type: "json"
};
export * as table from "./table.json" with {
  type: "json",
}
export { colors } from "./colors.json" assert {
  type: "json"
};
import colors from "./colors.json" assert {
  type: "json"
};
import defer * as charts from "./charts.js";
import source adder from "./adder.wasm";
export const later = () => import.defer("./later.js");
export const compiled = () => import.source("./adder.wasm");
export { type Shape as Form };
type Rows = (import("./store").Row)[];
const emit = define< { copied: [type: string] } >();
