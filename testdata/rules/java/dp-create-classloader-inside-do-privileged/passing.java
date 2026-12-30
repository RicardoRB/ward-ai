import java.security.AccessController;
import java.security.PrivilegedAction;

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

class PrivilegedAnonymous {
  Object good(java.net.URL[] urls) {
    return java.security.AccessController.doPrivileged(
        new java.security.PrivilegedAction<Object>() {
          @Override
          public Object run() {
            return build(urls);
          }
        });
  }

  private Object build(java.net.URL[] urls) {
    return new java.net.URLClassLoader(urls);
  }
}
