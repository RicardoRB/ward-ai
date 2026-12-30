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
