export { default as settings } from "./settings.json" with { type: "json" };
export { names } from "./names.json" with { type: "json", };
export * from "./table.json" with { type: "json" };
export * as table from "./table.json" with { type: "json", }
import colors from "./colors.json" assert { type: "json" };
export { colors as palette } from "./colors.json" assert { type: "json" };
import "./theme.css" assert { type: "css" };
import "./reset.css"
assert(colors);
