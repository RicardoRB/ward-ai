

















class Sample {
  String ok(int a, String s) {
    return String.format("%s %d %n%%", s, a);
  }

  String indexed(int a) {
    return String.format("%1$d %1$d", a);
  }

  String array(Object[] values) {
    return String.format("%s %s", values);
  }

  static final String FMT = "%-1s %s";

  String constant(String name) {
    return String.format(FMT, "name", name);
  }

  String twoVariables(int a, int b) {
    return String.format(FMT, a, b);
  }

  String locale(int a) {
    return String.format(Locale.ROOT, "%s %s", a, a);
  }
}
