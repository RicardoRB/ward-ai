


class T<K> {
  boolean ok(@com.google.errorprone.annotations.CompatibleWith("K") Object o) { return true; }
  <Q> boolean fine(@com.google.errorprone.annotations.CompatibleWith("Q") Object o) { return true; }
  boolean plain(Object o) { return true; }
}
