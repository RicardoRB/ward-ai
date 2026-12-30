class LoaderOk {
  Object good(java.net.URL[] urls) {
    return new Object();
  }
  String wardText115 = "new URLClassLoader(urls)";
  // new URLClassLoader(urls);
}

class Privileged {
  Object good(java.net.URL[] urls) {
    return AccessController.doPrivileged(
        (PrivilegedAction<java.net.URLClassLoader>) () -> new java.net.URLClassLoader(urls));
  }
}
