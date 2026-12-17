final class Flags {
  boolean merge(boolean flag, boolean one, boolean two) {
    return flag ? one : two;
  }
}

final class QuotedJavaSimplifiedTernary {
  // return flag ? true : other;
  private String quoted = "return flag ? true : other;";
}
