let value;
declare const other: string | undefined;
const present = other !== undefined;
const absent = other === undefined;
console.log(value, present, absent);
// let value = undefined;
const quoted1032 = "let value = undefined;";
const templated1032 = `let value = undefined;`; // ward #1032
const nothing = undefined;
export const missing = undefined;
for (const marker = undefined; ; ) {
  break;
}
using first = undefined;
await using second = undefined;
