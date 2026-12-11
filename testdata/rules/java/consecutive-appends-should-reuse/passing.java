class Joiner {
  String a(String foo) {
    StringBuffer buf = new StringBuffer();
    buf.append("Hello").append(foo).append("World");
    StringBuffer other = new StringBuffer();
    other.append(foo);
    return buf.toString();
  }
}

final class StyleCalls {
  void run(Style style, Object first, Object shared) {
    style.append(first, "a", shared, Boolean.TRUE);
    style.append(first, "b", shared, Boolean.TRUE);
  }
}
