class Violating {
  Object a = Pattern.compile("(");
  boolean b = Pattern.matches("[a-", "x");
  Object c = Pattern.compile("\\p{NotAClass}");
}

class Braces {
  Object a = Pattern.compile("${name}");
  Object b = Pattern.compile("a{");
  Object c = Pattern.compile("a{,2}");
  Object d = Pattern.compile("a{2");
}
