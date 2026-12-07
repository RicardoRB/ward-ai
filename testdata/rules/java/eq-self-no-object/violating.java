class Child extends Base {
  public boolean equals(Child other) {
    return true;
  }
}

class Base {
  public boolean equals(Object o) { return true; }
  public int hashCode() { return 0; }
}
