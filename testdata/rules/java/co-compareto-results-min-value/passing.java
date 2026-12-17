final class Sample implements Comparable<Sample> {
  public int compareTo(Sample other) {
    return -1;
  }
}

interface Ordered {
  default int priority() {
    return 0;
  }

  final class First implements Ordered {
    @Override
    public int priority() {
      return Integer.MIN_VALUE;
    }
  }

  final class Late implements Ordered {
    private static final int LOWEST = Integer.MIN_VALUE;

    public int recompare() {
      return Integer.MIN_VALUE;
    }

    public int rank(String name) {
      return Integer.MIN_VALUE;
    }
  }
  String wardText57 = "return Integer.MIN_VALUE;";
  // return Integer.MIN_VALUE;
}
