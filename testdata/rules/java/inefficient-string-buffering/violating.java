class Buffers {
  StringBuffer a(String name) {
    return new StringBuffer("tmp = " + name);
  }
  void b(StringBuilder sb, String x) {
    sb.append(x + "!");
  }

  void c(StringBuilder sb, int count, String name, String other) {
    sb.append(count + "x");
    sb.append(Names.PREFIX + name);
    sb.append(name + other);
    sb.append(("a" + name));
    new StringBuilder(PREFIX + name + 1);
    sb.append(1 + 2 + name);
  }
  static final String PREFIX = "p-";
  void d(StringBuilder sb, String name) {
    final String mark = name;
    sb.append("a" + mark);
    String open = "(";
    sb.append(open + ")");
  }
  static final class Names {
    static final String PREFIX = "q-";
  }
}
