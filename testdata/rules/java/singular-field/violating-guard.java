final class Scale {
  private int factor;

  int apply(int value) {
    this.factor = 2;
    return value * this.factor;
  }
}
