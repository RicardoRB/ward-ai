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

  String wrap(String value) {
    return value;
  }

  int count(String value) {
    return value.length();
  }
}
