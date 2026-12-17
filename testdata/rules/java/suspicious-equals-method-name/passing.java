class Point {
  public boolean equals(Object other) {
    return false;
  }
}

class Named {
  void test_equals() {
  }

  boolean myequals(Named other) {
    return false;
  }
}

class Annotated {
  @Override
  public boolean equals(@Nullable Object other) {
    return false;
  }
}

class FinalAnnotated {
  @Override
  public boolean equals(final @Nullable Object other) {
    return false;
  }
}

class Qualified {
  @Override
  public boolean equals(java.lang.@Nullable Object other) {
    return false;
  }
}

class Plain {
  @Override
  public boolean equals(final Object other) {
    return false;
  }
}

class Qualifiedplain {
  public boolean equals(java.lang.Object other) {
    return false;
  }
}

class WithArguments {
  @Override
  public boolean equals(@Marker(name = "x", size = 2) Object other) {
    return false;
  }
}

class Helpers {
  boolean equals() {
    return false;
  }
}

class Utilities {
  static boolean equals(Object left, Object right) {
    return false;
  }
}
