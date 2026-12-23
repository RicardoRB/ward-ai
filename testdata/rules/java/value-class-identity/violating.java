final class Check {
  void test(Integer count) {
    synchronized (count) {
      System.out.println(count);
    }
    var cache = CacheBuilder.newBuilder().weakKeys().build();
  }
}
