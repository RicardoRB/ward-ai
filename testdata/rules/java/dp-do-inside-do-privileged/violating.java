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

final class Named {
  interface Action {
    Object run();
  }

  static Object doPrivileged(Action action) {
    return action.run();
  }

  void own(java.lang.reflect.Field field) {
    doPrivileged(
        () -> {
          field.setAccessible(true);
          return null;
        });
  }

  void later(java.lang.reflect.Field field) {
    java.security.AccessController.doPrivileged(
        (java.security.PrivilegedAction<Runnable>)
            () -> () -> field.setAccessible(true));
  }

  private Runnable deferred(java.lang.reflect.Field field) {
    return () -> field.setAccessible(true);
  }

  Object get(java.lang.reflect.Field field) {
    return java.security.AccessController.doPrivileged(
        (java.security.PrivilegedAction<Runnable>) () -> deferred(field));
  }
}
