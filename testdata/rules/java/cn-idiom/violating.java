class Sample implements Cloneable {
}
class WithOverload implements Cloneable {
  WithOverload clone(int depth) {
    return this;
  }
}
