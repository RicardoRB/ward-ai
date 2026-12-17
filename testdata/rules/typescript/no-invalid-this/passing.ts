function Counter() {
  this.count = 0;
}
const holder = {
  value: 1,
  read() {
    return this.value;
  },
  other: function () {
    return this.value;
  },
};
class Box {
  size = 1;
  grow() {
    const inner = () => this.size;
    return inner();
  }
}
Box.prototype.shrink = function () {
  return this.size;
};
// function plain() { return this.value; } in a comment
const text = "function plain() { return this.value; }";
function leaky(this: Holder, step: number) {
  this.value += step;
}

export const holder2 = {
  parse: function _parse(data) {
    return call(this, data);
  },
};
