class Name {
  @Override
  public boolean equals(Object o) {
    return o instanceof Object || o instanceof Comparable || o instanceof Sub;
  }
}

class Sub extends Name {
}

class Matcher {
  boolean equals(Object left, Object right) {
    return left instanceof String && right instanceof String;
  }
}
