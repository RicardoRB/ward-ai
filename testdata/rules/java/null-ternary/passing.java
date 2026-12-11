final class T {
  static long orDefault(Number value, long fallback) {
    return value == null ? fallback : value.longValue();
  }

  static long pick(Object value) {
    return 1L;
  }

  Integer run(boolean c, Long d) {
    Integer x = c ? null : 1;
    int y = c ? 2 : 1;
    long z = orDefault(d == null ? null : d, 1000L);
    long w = orDefault(c ? 1L : null, 5L);
    long v = pick(orDefault(c ? null : 1L, 2L));
    long u = pick(c ? null : 1L) + 1L;
    return x;
  }
}

final class QuotedJavaNullTernary {
  // int x = c ? null : 1;
  private String quoted = "int x = c ? null : 1;";
}
