final class Holder {
  private final int[] values = new int[3];

  int[] values() {
    return values;
  }
}

final class Leaked {
  private final int[] values = new int[3];
  private final int[] other = new int[3];
  private final int[] third = new int[3];

  private int[] values() {
    return values;
  }

  private int[] other() {
    return other;
  }

  private int[] third() {
    return third;
  }

  Object expose() {
    return values();
  }

  void pass() {
    java.util.Arrays.sort(this.other());
  }

  java.util.function.Supplier<int[]> supply() {
    return this::third;
  }
}

final class Rows {
  private final int[][] grid = new int[2][2];

  private int[][] grid() {
    return grid; // hit
  }

  int[] first() {
    return grid()[0];
  }
}
