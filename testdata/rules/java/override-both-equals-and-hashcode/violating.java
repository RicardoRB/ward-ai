class Point {
  private final int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Point;
  }
}

class Annotated {
  private final int x;

  @Override
  public boolean equals(@Nullable Object other) {
    return other instanceof Annotated;
  }
}

class HashOnly {
  private final int x;

  @Override
  public int hashCode() {
    return x;
  }
}

class Outer {
  private final int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Outer;
  }

  @Override
  public int hashCode() {
    return x;
  }

  static class Nested {
    @Override
    public boolean equals(java.lang.@Nullable Object other) {
      return other instanceof Nested;
    }
  }
}
