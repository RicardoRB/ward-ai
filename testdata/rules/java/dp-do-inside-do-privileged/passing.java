final class Check {
  void open(java.lang.reflect.Field field) {
    field.setAccessible(false);
  }
  String wardText116 = "f.setAccessible(true)";
  // f.setAccessible(true);
}

final class Compliant {
  void lambda(java.lang.reflect.Field field) {
    java.security.AccessController.doPrivileged(
        (java.security.PrivilegedAction<Void>)
            () -> {
              field.setAccessible(true);
              return null;
            });
  }

  void anonymous(java.lang.reflect.Field field) {
    java.security.AccessController.doPrivileged(
        new java.security.PrivilegedAction<Void>() {
          @Override
          public Void run() {
            field.setAccessible(true);
            return null;
          }
        });
  }

  void behindLocal(java.lang.reflect.Field field) {
    java.security.PrivilegedAction<Void> open =
        () -> {
          field.setAccessible(true);
          return null;
        };
    java.security.AccessController.doPrivileged(open);
  }

  void helper(java.lang.reflect.Field field) {
    java.security.AccessController.doPrivileged(
        (java.security.PrivilegedAction<Void>)
            () -> {
              unlock(field);
              return null;
            });
  }

  private void unlock(java.lang.reflect.Field field) {
    field.setAccessible(true);
  }
}
