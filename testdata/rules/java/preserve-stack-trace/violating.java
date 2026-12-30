final class Reader {
  void read() {
    try {
      parse();
    } catch (Exception e) {
      throw new IllegalStateException(e.getMessage());
    }
  }
}

class LostWrapper {
  void invoke(java.lang.reflect.Method method) throws Exception {
    try {
      method.invoke(null);
    } catch (java.lang.reflect.InvocationTargetException e) {
      throw new IllegalStateException(e.getMessage());
    }
    try {
      method.invoke(null);
    } catch (java.io.IOException e) {
      throw new IllegalStateException(e.getCause());
    }
    try {
      method.invoke(null);
    } catch (java.lang.reflect.InvocationTargetException | IllegalAccessException e) {
      throw new IllegalStateException(e.getCause());
    }
  }
}
