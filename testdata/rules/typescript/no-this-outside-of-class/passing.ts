class K {
  m() {
    return this.x;
  }
  static s = () => this;
}
function plain() {
  return this;
}
const o = {
  m() {
    return this;
  },
  get g() {
    return this;
  },
};
// this.commented = 1;
const text = "this.quoted = 1";

spy(function (key) {
  return base.call(this, key);
});

const h = async function () {
  return this.x;
};
run(async function (a) {
  await a;
  return this.y;
});
