final class Check {
  void open(java.lang.reflect.Field field) {
    field.setAccessible(true);
  }
}

final class Outside {
  void direct(java.lang.reflect.Field field) {
    unlock(field);
    java.security.AccessController.doPrivileged(
        (java.security.PrivilegedAction<Void>)
            () -> {
              unlock(field);
              new Thread(() -> field.setAccessible(true)).start();
              return null;
            });
  }

  private void unlock(java.lang.reflect.Field field) {
    field.setAccessible(true);
  }

  void escapes(java.lang.reflect.Field field) {
    java.security.PrivilegedAction<Void> open =
        () -> {
          field.setAccessible(true);
          return null;
        };
    open.run();
  }
}
