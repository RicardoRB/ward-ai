class Sample {
  private void readObject(java.io.ObjectInputStream in) {
    restore();
  }

  private void restore() {}
}


class Registry {
  private Object readObject(String key) {
    return lookup(key);
  }

  Object lookup(String key) {
    return key;
  }
}

class Loader {
  private void readObject(String key, int flags) {
    reload();
  }

  void reload() {}
}
