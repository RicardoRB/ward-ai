// passes
final class Check {
  void test(String name) {
    synchronized (name) {
      System.out.println(name);
    }
    int hash = System.identityHashCode(name);
    int boxed = System.identityHashCode(Integer.valueOf(1));
  }
}
