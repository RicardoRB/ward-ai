class Buffers {
  StringBuffer a(String name) {
    StringBuffer sb = new StringBuffer("tmp = ");
    sb.append(name);
    return sb;
  }
  void c(Edit edit, String x) {
    edit.append("\n" + x);
  }

  static final String PREFIX = "p-";
  static final int WIDTH = 3;

  void d(StringBuilder sb, int level, int count, int n) {
    sb.append(level + 1);
    new StringBuilder(count * n + count - 1);
    sb.append("\t" + "\n");
    sb.append(PREFIX + "x");
    sb.append(PREFIX + 1 + WIDTH);
    sb.append(('a' + 1));
  }

  void e(StringBuilder sb, String name) {
    sb.append(wrap("a" + name));
    sb.append("x", 0, count("a" + name));
    sb.append(name);
  }

  void f(StringBuilder sb) {
    final String mark = "*";
    new StringBuilder("a" + mark + "b");
  }

  static final String JOINED = "a" + "b";

  void g(StringBuilder sb) {
    sb.append(JOINED + "x");
    sb.append(Marks.OPEN_CLOSE);
    final String p = "a" + 1;
    final String q = p + "x";
    final var r = (q + JOINED) + 'y';
    sb.append(q + "!");
    new StringBuilder(r + p);
  }

  interface Marks {
    String OPEN = "(" + "";
    String OPEN_CLOSE = OPEN + ")";

    default void wrap(StringBuilder sb) {
      sb.append(OPEN + "x");
    }
  }

  String wrap(String value) {
    return value;
  }

  int count(String value) {
    return value.length();
  }
}
