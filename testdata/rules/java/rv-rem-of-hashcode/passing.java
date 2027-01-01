final class Check {
  int bucket(Object key, int size) {
    return Math.floorMod(key.hashCode(), size);
  }
}

final class QuotedJavaRvRemOfHashcode {
  // return key.hashCode() % size;
  private String quoted = "return key.hashCode() % size;";
}

final class Corrected {
  int absolute(Object key, int size) {
    return Math.abs(key.hashCode() % size) + Math.abs((key.hashCode() % size));
  }

  int shifted(Object key, int size) {
    return (key.hashCode() % size + size) % size;
  }

  int adjusted(Object key, int size) {
    int slot = key.hashCode() % size;
    if (slot < 0) {
      slot += size;
    }
    return slot;
  }

  int chosen(Object key, int size) {
    int slot = key.hashCode() % size;
    return slot < 0 ? slot + size : slot;
  }
}
