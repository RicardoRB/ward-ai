











class Sample {
  boolean run(Box<String> box, String name) {
    return box.has(name);
  }
}

class Box<K> {
  boolean has(@com.google.errorprone.annotations.CompatibleWith("K") Object o) {
    return false;
  }
}
