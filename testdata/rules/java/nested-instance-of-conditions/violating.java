class NestedInstanceOf {
  void nested(Object o) {
    if (o instanceof String) {
      if (o instanceof Integer) {
        System.out.println("never");
      }
    }
  }

  void conjunction(Object o, boolean flag) {
    if (flag && o instanceof Long) {
      if (flag && o instanceof Double) {
        System.out.println("never");
      }
    }
  }
}
