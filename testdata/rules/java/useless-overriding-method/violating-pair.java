class Label {}

class Shape {
  @Override
  public boolean equals(Object other) {
    return other == this;
  }

  @Override
  public int hashCode() {
    return 31;
  }
}

final class Circle extends Shape {
  @Override
  public boolean equals(Object other) {
    return super.equals(other);
  }

  @Override
  public int hashCode() {
    return super.hashCode();
  }
}

final class Square extends Shape {
  @Override
  public int hashCode() {
    return super.hashCode();
  }
}

final class Receipt {
  public boolean equals(Label other) {
    return other != null;
  }

  @Override
  public int hashCode() {
    return super.hashCode();
  }
}

final class Envelope {
  @Override
  public int hashCode() {
    return super.hashCode();
  }

  static final class Stamp {
    @Override
    public boolean equals(Object other) {
      return other instanceof Stamp;
    }

    @Override
    public int hashCode() {
      return 7;
    }
  }
}
