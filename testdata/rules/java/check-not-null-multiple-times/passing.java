final class T {
  T(Object a, Object b) {
    checkNotNull(a);
    checkNotNull(b);
  }
}

final class U {
  U(Object a) {
    Checks.checkNotNull(a);
    Checks.checkNotNull(a);
  }
}
