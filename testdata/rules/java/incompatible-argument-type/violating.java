class Sample {
  boolean run(Box<String> box, Integer key) {
    return box.has(key);
  }
}

class Box<K> {
  boolean has(@com.google.errorprone.annotations.CompatibleWith("K") Object o) {
    return false;
  }
}
