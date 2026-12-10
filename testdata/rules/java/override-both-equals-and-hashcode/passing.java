class Point {
  private final int x;

  @Override
  public boolean equals(Object other) {
    return other instanceof Point;
  }

  @Override
  public int hashCode() {
    return x;
  }
}

class Pair {
  private final int first;

  @Override
  public boolean equals(final Object other) {
    return other instanceof Pair;
  }

  @Override
  public int hashCode() {
    return first;
  }
}

class Matcher {
  boolean looksLikeEquals(String source) {
    return source.contains("boolean equals(Object other)");
  }
}

class Annotated {
  private final int x;

  @Override
  public boolean equals(@Nullable Object other) {
    return other instanceof Annotated;
  }

  @Override
  public int hashCode() {
    return x;
  }
}

class FinalAnnotated {
  private final int x;

  @Override
  public boolean equals(final @Nullable Object other) {
    return other instanceof FinalAnnotated;
  }

  @Override
  public int hashCode() {
    return x;
  }
}

class Qualified {
  private final int x;

  @Override
  public boolean equals(java.lang.@Nullable Object other) {
    return other instanceof Qualified;
  }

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
    private final int y;

    @Override
    public boolean equals(@Nullable Object other) {
      return other instanceof Nested;
    }

    @Override
    public int hashCode() {
      return y;
    }
  }
}
