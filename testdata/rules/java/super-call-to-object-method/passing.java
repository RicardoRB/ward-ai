class Passing extends Base {
  @Override
  public boolean equals(Object other) {
    return super.equals(other);
  }
}

class Plain {
  @Override
  public String toString() {
    return super.toString();
  }

  Object view() {
    return new Base() {
      @Override
      public int hashCode() {
        return super.hashCode();
      }
    };
  }

  // return super.equals(other);
  String note = "return super.equals(other);";
}
