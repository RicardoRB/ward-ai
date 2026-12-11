abstract class Shape {
  @Override
  public boolean equals(Object other) {
    return other == this;
  }

  boolean equals(Shape other, int tolerance) {
    return true;
  }
}

class Square {
  boolean equals(Square other) {
    return true;
  }
  String wardText126 = "abstract class A { boolean equals(A other) { return true; } }";
  // abstract class A { boolean equals(A other) { return true; } }
}
