const o = {
  a: 1,
  a: 2,
};
const twoSetters = {
  set a(v) {},
  set a(v) {},
};
const getterAndProperty = {
  get b() {
    return 1;
  },
  b: 1,
};
