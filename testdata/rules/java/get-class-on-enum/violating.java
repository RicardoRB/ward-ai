enum Op {
  PLUS {
    int apply(int x) {
      return x;
    }
  };

  abstract int apply(int x);

  Class<?> kind() {
    return getClass();
  }

  Class<?> other() {
    return this.getClass();
  }
}
