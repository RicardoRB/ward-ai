import x from "module-name";
import y from "module-name";
import z from "module-name";
import w from "module-name";
const a = "alpha";
const b = "alpha";
const c = "alpha";
const short = ["ab", "ab", "ab", "ab"];
const quoted = 'say "alpha" "alpha" "alpha" "alpha"';
// "alpha" "alpha" "alpha" "alpha"
const templated1032 = `"alpha" "alpha" "alpha" "alpha"`; // ward #1032
function kind(x) {
  if (typeof x === "string") return 1;
  if (typeof x !== "string") return 2;
  if ("function" == typeof x) return 3;
  if (typeof x != "function") return 4;
  if (typeof x === "string") return 5;
  if (typeof x === "string") return 6;
  return typeof x === "function";
}
