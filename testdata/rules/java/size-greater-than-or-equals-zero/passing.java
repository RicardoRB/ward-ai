@interface Res {
  long size() default -1;
}

final class Other {
  int length = -1;

  long length() {
    return -1;
  }
}

final class T {
  boolean run(java.util.List<String> a, java.util.Random r, int n, Res res, Other other) {
    boolean b = a.size() > 0;
    boolean x = res.size() >= 0;
    boolean y = other.length() >= 0;
    boolean z = other.length >= 0;
    Long first = res.size() >= 0 ? res.size() : null;
    return b && x && y && z && first != null;
  }
}
