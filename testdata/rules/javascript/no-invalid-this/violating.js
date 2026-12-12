function plain() {
  return this.value;
}
class Box {
  run() {
    function inner() {
      return this;
    }
    return inner;
  }
}
