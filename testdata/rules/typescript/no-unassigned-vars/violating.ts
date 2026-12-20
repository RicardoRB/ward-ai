let a;
console.log(a);
var b;
f(b);
declare var ambientOk: number;
let stillBad: number;
console.log(stillBad);
namespace Box {
  let inner: number;
  console.log(inner);
}
let unset: string | undefined;
let sibling: string | undefined;
[1].forEach((id) => {
  sibling = String(id);
});
console.log(unset, sibling);
