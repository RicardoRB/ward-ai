final class T {
  void run(java.util.List<String> a, java.util.Random r, int n) {
    assertEquals(a, n);
  }
}

final class QuotedJavaSelfAssertion {
  // assertEquals(a, a);
  private String quoted = "assertEquals(a, a);";
}

final class Reflexivity {
  void equalsIsReflexive(java.util.List<String> range) {
    assertEquals(range, range);
  }
}
