


























































declare const v: any;
async function f(): Promise<string> {
  return v;
}
function keys<T extends object>(s: T): Box<keyof T> {
  return v;
}
function hash<A extends string>(a: A): Tag<`${A}_x`> {
  return v;
}
function index<U extends string[]>(u: U): { [k in U[number]]: k } {
  return v;
}
function pick<T>(): T extends string ? { a: string } : { b: number } {
  return v;
}
function names<T>(): keyof T {
  return v;
}













const doubled = [1, 2].map((n) => {
  return v;
});
