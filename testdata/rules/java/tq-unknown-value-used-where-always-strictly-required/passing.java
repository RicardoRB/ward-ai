// passes
@TypeQualifier
@interface Tainted {
  When when() default When.ALWAYS;
}

@TypeQualifier
@interface Strict {}

final class Check {
  void need(@Strict String value) {}

  void test(@Strict String text) {
    need(text);
  }

  @Strict
  String coerce(String text) {
    return text;
  }

  @Strict
  String coerceThroughLocal(String text) {
    String copy = text;
    return copy;
  }
}
