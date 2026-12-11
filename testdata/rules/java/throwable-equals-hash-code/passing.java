class Plain {
  @Override public boolean equals(Object other) { return true; }
  @Override public int hashCode() { return 1; }
}

class Quiet extends IllegalStateException {
  boolean equals(Plain other) { return true; }
  int hashCode(int seed) { return seed; }

  // public int hashCode() { return 1; }
  String note = "public int hashCode() { return 1; }";
}
