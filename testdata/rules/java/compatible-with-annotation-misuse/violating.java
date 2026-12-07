class T<K> {
  boolean ok(@com.google.errorprone.annotations.CompatibleWith("K") Object o) { return true; }
  boolean bad(@com.google.errorprone.annotations.CompatibleWith("Q") Object o) { return true; }
}
