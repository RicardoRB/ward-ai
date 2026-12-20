let c;
c = 1;
console.log(c);
let d = 2;
const e = 3;
let g;
g++;
let h;
declare var Holder: { new (): object };
declare let ambientCounter: number;
declare const ambientLimit: number;
console.log(Holder, ambientCounter, ambientLimit);
declare module "virtual:things" {
  let counter: number;
  var flag: boolean;
  function inner(): void;
  export { inner as run, counter, flag };
}
declare global {
  let shared: string;
  var sharedVar: string;
}
console.log(shared, sharedVar);
let first: string | undefined;
let second: string | undefined;
[1].forEach((id) => {
  first = second = String(id);
});
console.log(first, second);
let chained: string | undefined;
let other: string | undefined;
const register = (id: string) => {
  other = chained = id;
};
register('x');
console.log(chained, other);
let p1: number | undefined;
let q1: number | undefined;
p1 = q1 = 1;
console.log(p1, q1);
let p2: number | undefined;
let q2: number | undefined;
[1].forEach(() => {
  p2 = q2 = 1;
});
console.log(p2, q2);
let p3: number | undefined;
let q3: number | undefined;
[1].forEach(() => {
  p3 = q3 = String(1);
});
console.log(p3, q3);
