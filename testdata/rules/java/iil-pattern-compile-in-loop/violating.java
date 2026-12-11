class Compile {
  void bad(java.util.List<String> xs) {
    for (String x : xs) {
      java.util.regex.Pattern.compile("a+b");
    }
  }
}
class CompileWhile {
  boolean bad(java.util.Iterator<String> it) {
    int n = 0;
    while (it.hasNext()) {
      Pattern.compile("[0-9]+");
      it.next();
    }
    return n == 0;
  }
}
