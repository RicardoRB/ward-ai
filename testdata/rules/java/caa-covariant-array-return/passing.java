class Holder {
  Object[] plain() {
    return new Object[3];
  }

  String[] typed() {
    return new String[3];
  }

  Object single() {
    return new String[3];
  }
}

final class QuotedArray {
  // return new String[3];
  private String quoted = "return new String[3];";
}
