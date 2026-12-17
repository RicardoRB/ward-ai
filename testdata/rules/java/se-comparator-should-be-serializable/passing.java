class Sample implements java.util.Comparator<String>, java.io.Serializable {
  public int compare(String a, String b) {
    return 0;
  }
}

final class QuotedJavaSeComparatorShouldBeSerializable {
  // class Sample implements java.util.Comparator<String> {
  private String quoted = "class Sample implements java.util.Comparator<String> {";
}
