export function f() {
  const local = 1;
  const maxValue2 = 2;
  let Mutable = 3;
  return local + maxValue2 + Mutable;
}
export const TOP_LEVEL = 1;
// const Local = 1;
const quoted1032 = "const Local = 1;";
const templated1032 = `const Local = 1;`; // ward #1032
export function render() {
  const Counter = () => 1;
  const Page = function () {
    return 2;
  };
  return Counter() + Page();
}
