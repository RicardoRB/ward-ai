import defer * as charts from "./charts.js";
import source adder from "./adder.wasm";
import defer from "./defer.js";
import source from "./source.js";

export const later = () => import.defer("./later.js");
export const compiled = () => import.source("./adder.wasm");
export const here = import.meta.url;
