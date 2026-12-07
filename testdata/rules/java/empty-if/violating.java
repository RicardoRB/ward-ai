final class Checks {
  void check(boolean ready) {
    if (ready) {
    }
  }

  void nested(Object value) {
    if (accepts((value != null) && (matches(((value)))))) {
    }
  }

  boolean accepts(boolean flag) {
    return flag;
  }

  boolean matches(Object value) {
    return value != null;
  }
}
