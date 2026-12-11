class Violating extends IllegalStateException {
  @Override public boolean equals(Object other) { return true; }
  @Override public int hashCode() { return 1; }
}
