final class Check {
  void test(int value) {
    int doubled = value * 2;
    doubled = doubled + 1;
  }
}

final class Idle {
  private int total;

  void halve(int value) {
    int half = value / 2 + this.total;
    half = half % 10;
  }
}

final class Constants {
  void limit() {
    int top = Integer.MAX_VALUE;
  }
}
