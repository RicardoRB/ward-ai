class Name {
  String v;

  @Override
  public boolean equals(Object o) {
    if (o instanceof Name) {
      return true;
    }
    return o instanceof String;
  }
}

class Code {
  boolean equals(Object left, Object right) {
    return left instanceof String && right instanceof String;
  }

  @Override
  public boolean equals(Object o) {
    return o instanceof Integer;
  }
}
