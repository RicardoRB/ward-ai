const limit = 3;
let total = 0;
for (let i = 0; i < limit; i += 1) {
  total += i;
}
const note = 'var is only text here';
// var in a comment
declare global {
  var __wardProbeFlag: boolean | undefined;
}
export {};
