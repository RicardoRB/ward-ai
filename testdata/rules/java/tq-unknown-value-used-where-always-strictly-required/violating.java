@TypeQualifier
@interface Tainted {
  When when() default When.ALWAYS;
}

@TypeQualifier
@interface Strict {}

final class Check {
  void need(@Strict String value) {}

  void test(String text) {
    need(text);
  }
}

final class Other {
  private String kept;

  @Strict
  String stored(String text) {
    return kept;
  }
}
