class Passing {
  long b = (long) 2;
  int d = (int) 1L;
  Object o = (Object) "x";
}

final class QuotedJavaUnnecessaryCast {
  // int a = (int) 1;
  private String quoted = "int a = (int) 1;";
}
