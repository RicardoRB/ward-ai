final class Hidden {
  public int size;

  public void run() {
    System.out.println("run");
  }

  public static final class Nested {
    public void nested() {}
  }

  Hidden() {}

  public Hidden(int size) {
    this.size = size;
  }

  public <T> T same(T value) {
    return value;
  }
}

record Pair(int left, int right) {
  public Pair {
    left = Math.abs(left);
  }
}

final class Lookalike {
  public String toString(String prefix) {
    return prefix;
  }

  public boolean equals(Lookalike other) {
    return other == this;
  }

  public int hashCode(int seed) {
    return seed;
  }
}
