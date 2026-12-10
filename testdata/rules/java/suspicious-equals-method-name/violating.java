class Point {
  boolean equals(Point other) {
    return false;
  }
}

class Annotated {
  boolean equals(@Nullable Annotated other) {
    return false;
  }
}

class Qualified {
  boolean equals(java.lang.@Nullable String other) {
    return false;
  }
}

class Varargs {
  boolean equals(Object... others) {
    return false;
  }
}

class Arrays {
  boolean equals(@Nullable Object[] others) {
    return false;
  }
}

class Helpers {
  static boolean equals(Object left, Object right) {
    return false;
  }
}
