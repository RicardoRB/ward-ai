final class Check {
  int bucket(Object key, int size) {
    return Math.floorMod(key.hashCode(), size);
  }
}

final class QuotedJavaRvRemOfHashcode {
  // return key.hashCode() % size;
  private String quoted = "return key.hashCode() % size;";
}
