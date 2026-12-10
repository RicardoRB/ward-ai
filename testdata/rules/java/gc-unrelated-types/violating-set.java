// a Set has only remove(Object), so the int is boxed to an Integer
final class Dropper {
  // never equal to a Long
  void drop(java.util.Set<Long> seen) {
    seen.remove(0);
  }
}
