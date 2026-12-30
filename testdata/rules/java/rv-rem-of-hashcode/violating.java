final class Check {
  int bucket(Object key, int size) {
    return key.hashCode() % size;
  }
}

final class Wrong {
  int inside(Object key, int size) {
    return Math.abs(clamp(key.hashCode() % size));
  }

  int once(Object key, int size) {
    return (key.hashCode() % size + size) % 7;
  }

  int unchecked(Object key, int size) {
    int slot = key.hashCode() % size;
    if (slot < 0) {
      slot += 1;
    }
    return slot;
  }
}

final class Own {
  static final class Math {
    static int abs(int value) {
      return value;
    }
  }

  int slot(Object key, int size) {
    return Math.abs(key.hashCode() % size);
  }
}
