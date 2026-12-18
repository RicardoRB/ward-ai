final class Point {
  final int x;

  Point(int x) {
    this.x = x;
  }

  String describe(Point other) {
    return other.toString();
  }

  String self() {
    return this.toString();
  }
}
