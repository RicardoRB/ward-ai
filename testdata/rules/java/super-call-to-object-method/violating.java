class Violating {
  @Override
  public boolean equals(Object other) {
    return super.equals(other);
  }

  @Override
  public int hashCode() {
    return 31 * super.hashCode();
  }
}
