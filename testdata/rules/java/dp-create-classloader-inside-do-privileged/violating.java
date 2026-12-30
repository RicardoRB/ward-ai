class Loader {
  Object bad(java.net.URL[] urls) {
    return new java.net.URLClassLoader(urls);
  }
}

class Elsewhere {
  Object bad(java.net.URL[] urls) {
    return wrap(new java.net.URLClassLoader(urls));
  }
}

class BuiltBefore {
  Object f(java.net.URL[] urls) {
    return AccessController.doPrivileged(new Holder(new java.net.URLClassLoader(urls))); // BAD
  }

  Object g(java.net.URL[] urls) {
    return AccessController.doPrivileged(() -> 1, new java.net.URLClassLoader(urls).hashCode()); // BAD
  }
}

class OwnName {
  interface Action {
    Object run();
  }

  static Object doPrivileged(Action action) {
    return action.run();
  }

  Object own(java.net.URL[] urls) {
    return doPrivileged(() -> new java.net.URLClassLoader(urls));
  }

  Object ownObject(Security security, java.net.URL[] urls) {
    return security.doPrivileged(() -> new java.net.URLClassLoader(urls));
  }

  Object later(java.net.URL[] urls) {
    return java.security.AccessController.doPrivileged(
        (java.security.PrivilegedAction<java.util.function.Supplier<Object>>)
            () -> () -> new java.net.URLClassLoader(urls));
  }

  Object thread(java.net.URL[] urls) {
    return java.security.AccessController.doPrivileged(
        (java.security.PrivilegedAction<Thread>)
            () -> new Thread(() -> new java.net.URLClassLoader(urls)));
  }
}
