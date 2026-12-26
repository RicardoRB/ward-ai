
class Same extends Base {
  static int counter;

  void touch() {}
}

class Own extends Base {
  int extra;

  public boolean equals(Object o) {
    return true;
  }
}

class Fresh {
  int field;
}

class Base {
  public boolean equals(Object o) { return true; }
  public int hashCode() { return 0; }
}

class Handle {
  public boolean equals(Object o) { return this == o; }
}

class Lease extends Handle {
  int term;
}

class Pass extends Handle {
  public boolean equals(Object o) { return super.equals(o); }
}

class DayPass extends Pass {
  int day;
}

abstract class Ranking extends java.util.AbstractList<String> {
  int season;
}

abstract class Span {
  abstract int start();

  public boolean equals(Object o) { return o instanceof Span && ((Span) o).start() == start(); }
}

class Shift extends Span {
  private final int begin;

  Shift(int begin) {
    this.begin = begin;
  }

  int start() {
    return this.begin;
  }
}
