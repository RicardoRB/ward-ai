final class Reader {
  void read() {
    try {
      parse();
    } catch (Exception e) {
      throw new IllegalStateException(e);
    }
  }
  void rethrow() {
    try {
      parse();
    } catch (IllegalStateException e) {
      throw e;
    }
  }
}

class Reflective {
  void invoke(java.lang.reflect.Method method) throws Exception {
    try {
      method.invoke(null);
    } catch (java.lang.reflect.InvocationTargetException e) {
      throw new IllegalStateException(e.getCause());
    }
    try {
      method.invoke(null);
    } catch (java.lang.reflect.InvocationTargetException e) {
      throw new IllegalStateException("failed", e.getTargetException());
    }
    try {
      java.security.AccessController.doPrivileged(action);
    } catch (java.security.PrivilegedActionException e) {
      throw new IllegalStateException(e.getException());
    }
  }
}
