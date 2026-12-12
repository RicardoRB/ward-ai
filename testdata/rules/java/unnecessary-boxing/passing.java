class Passing {
  Integer a = Integer.valueOf("1");
  int b = 1;
  Integer c = Integer.valueOf(b);
}

final class QuotedJavaUnnecessaryBoxing {
  // Integer a = Integer.valueOf(1);
  private String quoted = "Integer a = Integer.valueOf(1);";
}
