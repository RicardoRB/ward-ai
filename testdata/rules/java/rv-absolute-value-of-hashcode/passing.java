final class Hashes {
  int slot(Object key) {
    return key.hashCode() & 0x7fffffff;
  }
}

final class QuotedJavaRvAbsoluteValueOfHashcode {
  // return Math.abs(key.hashCode());
  private String quoted = "return Math.abs(key.hashCode());";
}
