final class Check {
  int twice(int value) {
    value = 3;
    return value;
  }
}

final class QuotedJavaSaLocalDoubleAssignment {
  // value = value = 3;
  private String quoted = "value = value = 3;";
}
