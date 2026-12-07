import java.util.List;

class Passing {
  List<String> names;
  String text;
  java.util.Map<String, String> map;
}

record Req(@Size(max = Other.MAX) String code) {
  static final int MAX = 10;

  int twice() {
    return MAX * 2;
  }
}

class Outer {
  static final int MAX = 1;

  static class Inner {
    static final int MAX = 2;

    int read() {
      return Outer.MAX;
    }
  }

  int local(final int max) {
    final int MAX = max;
    return Outer.MAX + MAX;
  }
}
