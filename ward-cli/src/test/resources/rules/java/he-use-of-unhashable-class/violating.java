import java.util.HashSet; final class Check {
  Object make() {
    return new HashSet<Key>();
  }
}

class Key {
  public boolean equals(Object o) { return true; }
}
