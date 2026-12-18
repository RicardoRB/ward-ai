class ObjectToStringPassing {
  static final class Named {
    @Override
    public String toString() {
      return "named";
    }
  }

  static class Open {}

  static final class Child extends Named {}

  static final class Holder {
    final Open open = new Open();
  }

  record Pair(int a, int b) {}

  enum Color { RED }

  String declared(Named n) {
    return n.toString();
  }

  String inherited(Child c) {
    return c.toString();
  }

  String extendable(Open o) {
    return o.toString();
  }

  String generated(Pair p, Color c) {
    return p.toString() + c.toString();
  }

  String library(String s, StringBuilder b, Integer i) {
    return s.toString() + b.toString() + i.toString();
  }

  String argument(Holder h) {
    return String.valueOf(h);
  }
}
