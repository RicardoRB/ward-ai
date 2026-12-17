class Point {
  int x;

  @Override
  public boolean equals(Object o) {
    if (this == o) {
      return true;
    }
    if (o == null || getClass() != o.getClass()) {
      return false;
    }
    return x == ((Point) o).x;
  }

  @Override
  public int hashCode() {
    return x;
  }
}

class Pair {
  int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Pair && ((Pair) other).x == x;
  }

  public boolean same(Object o) {
    return getClass() == o.getClass();
  }
}

final class QuotedEquals {
  // getClass() != o.getClass()
  private String quoted = "public boolean equals(Object o) { return getClass() != o.getClass(); }";
}
