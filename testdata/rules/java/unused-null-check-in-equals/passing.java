class Pair {
  boolean same(String a, String b) {
    return a != null && a.equals(b);
  }
}

final class QuotedJavaUnusedNullCheckInEquals {
  // return a != null && b.equals(a);
  private String quoted = "return a != null && b.equals(a);";
}
