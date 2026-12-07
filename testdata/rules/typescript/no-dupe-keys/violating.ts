const o = {
  a: 1,
  a: 2,
};
const withSpread = { ...{ k: 1 }, a: 1, a: 2 };
const twoGetters = {
  get a() {
    return 1;
  },
  get a() {
    return 2;
  },
};
const getterAndProperty = {
  get b() {
    return 1;
  },
  b: 1,
};
const pairThenSetter = {
  get c() {
    return 1;
  },
  set c(v: number) {},
  set c(v: number) {},
};
