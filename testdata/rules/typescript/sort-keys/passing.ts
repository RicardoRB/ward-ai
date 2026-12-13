const config = {
  alpha: 1,
  beta: 2,
  beta2: 3,
  delta: "b a",
  epsilon: 'z y',
  get gamma() {
    return 4;
  },
  set gamma(value) {},
};
const spread = { b: 1, ...other, a: 2 };
const computed = { b: 1, [key]: 2, c: 3 };
const single = { only: 1 };
// const commented = { b: 1, a: 2 };
const text = "{ b: 1, a: 2 }";
const { server, listen } = createServer({}, handler);
const { b: first, a: second } = pair;
function pick({ z, y }: Pair) {
  return [z, y];
}
