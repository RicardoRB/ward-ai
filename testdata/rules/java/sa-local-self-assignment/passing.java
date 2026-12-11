final class Check {
  int copy(int value, int other) {
    value = other;
    return value;
  }
}

final class QuotedJavaSaLocalSelfAssignment {
  // value = value;
  private String quoted = "value = value;";
}
