import static java.util.Objects.isNull;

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

final class HelperChecked {
  int x;

  @Override
  public boolean equals(Object o) {
    if (java.util.Objects.isNull(o)) {
      return false;
    }
    return getClass() == o.getClass();
  }

  @Override
  public int hashCode() {
    return x;
  }
}

final class StaticallyImported {
  int x;

  @Override
  public boolean equals(Object o) {
    if (isNull(o)) {
      return false;
    }
    return getClass() == o.getClass();
  }

  @Override
  public int hashCode() {
    return x;
  }
}
