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

final class OnlyReads {
  private static final int LIMIT = 10;

  void read(java.awt.Point point) {
    int x = point.x;
  }

  void length(int[] values) {
    int size = values.length;
  }

  void constant() {
    int top = OnlyReads.LIMIT;
  }

  void divide(int left, int right) {
    int quotient = left / right;
  }

  void shrink(int total, int parts) {
    total %= parts;
  }
}
