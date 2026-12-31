final class T {
  @NoAllocation
  int run() {
    return 1;
  }

  int other() {
    return new Object().hashCode();
  }
}

final class Checked {
  @NoAllocation
  int half(int value) {
    if (value < 0) {
      throw new IllegalArgumentException(new StringBuilder("negative: ").append(value).toString());
    }
    return value / 2;
  }
}
