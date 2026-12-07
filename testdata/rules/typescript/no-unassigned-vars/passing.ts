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
