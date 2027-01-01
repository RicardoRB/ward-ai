class Sample implements Cloneable {
}
class WithOverload implements Cloneable {
  WithOverload clone(int depth) {
    return this;
  }
}

class Delegating implements Cloneable { // hit
  static class Part {
    Object copy() throws CloneNotSupportedException {
      return super.clone();
    }
  }
}
