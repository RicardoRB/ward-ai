class Sub extends Base {
  int extra;
}

class Base {
  public boolean equals(Object o) { return true; }
  public int hashCode() { return 0; }
}
