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
