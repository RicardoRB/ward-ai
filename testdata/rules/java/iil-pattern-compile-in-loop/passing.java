class CompileOk {
  void good(java.util.List<String> xs) {
    java.util.regex.Pattern p = java.util.regex.Pattern.compile("a");
    for (String x : xs) {
      p.matcher(x);
    }
  }
  String wardText175 = "while (go) { Pattern.compile(p); }";
  // while (go) { Pattern.compile(p); }
}
class CompileVaries {
  void each(java.util.List<String> xs, String prefix) {
    for (String x : xs) {
      java.util.regex.Pattern.compile(x);
      Pattern.compile(prefix + x);
    }
    for (String whitespace : new String[] {" ", "\t"}) {
      String text = whitespace + "(foo)$";
      Pattern.compile(text);
    }
    String next = "";
    while (next != null) {
      Pattern.compile(next);
      next = null;
    }
  }
}
