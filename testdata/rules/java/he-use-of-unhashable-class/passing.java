import java.util.HashSet; // passes
final class Check {
  Object make() {
    return new HashSet<Key>();
  }
}

class Key {
  public boolean equals(Object o) { return true; }
  public int hashCode() { return 0; }
}
