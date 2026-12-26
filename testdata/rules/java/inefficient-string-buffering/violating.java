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
  static String loose = "a" + "b";
  static final String CALLED = String.valueOf(1) + "b";
  static final String LATER;
  static final String FIXED = "a" + "b";
  static {
    LATER = "z";
  }

  void e(StringBuilder sb, String name) {
    String plain = "a" + "b";
    final String called = name.trim();
    final String given = name + "x";
    final String later;
    later = "z";
    sb.append(plain + "x");
    sb.append(called + "x");
    sb.append(given + "x");
    sb.append(later + "x");
    sb.append(loose + "x");
    sb.append(CALLED + "x");
    sb.append(LATER + "x");
  }

  void f(StringBuilder sb, String FIXED) {
    sb.append(FIXED + "x");
  }

  void g(StringBuilder sb) {
    String FIXED = "q";
    sb.append(FIXED + "x");
  }

  static final class Names {
    static final String PREFIX = "q-";
  }
}
