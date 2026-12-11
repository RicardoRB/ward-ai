while (foo) {
  bar();
}
{
  let scoped = 1;
}
export function f(h: string, id: string) {
  let a = 0;
  switch (h) {
    case "up": { a = 1; break; }
    case id: { a = 3; break; }
    default: { a = 2; }
  }
  return a;
}
// {
const quoted1032 = "{";
const templated1032 = `{`; // ward #1032
