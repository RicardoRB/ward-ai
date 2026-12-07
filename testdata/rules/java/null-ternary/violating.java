final class T {
  int run(boolean c, String s) {
    int x = c ? null : 1;
    long a = (c ? null : 1L);
    long b = (long) (c ? 1L : null);
    long d = s.isEmpty() ? null : 2L;
    final int e = c ? 1 : null;
    long f1 = s.indexOf(String.valueOf(1)) > 0 ? null : 1L;
    long f2 = Math.abs(Math.max(Math.min(1, 2), 3)) > 0 ? null : 1L;
    return x;
  }
}
