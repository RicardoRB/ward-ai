class Passing {
  void run() {
    try {
      work();
    } catch (Exception problem) {
      throw new IllegalStateException("work failed", problem);
    }
  }

  void other(Exception problem) {
    throw new IllegalStateException(problem.getMessage());
  }

  void third() {
    try {
      work();
    } catch (Exception problem) {
      throw new IllegalStateException(problem);
    }
  }

  void work() {}
}

class Attached {
  java.net.URI of(java.net.URL url) throws java.io.IOException {
    try {
      return url.toURI();
    } catch (java.net.URISyntaxException problem) {
      java.net.MalformedURLException wrapped = new java.net.MalformedURLException(problem.getMessage());
      wrapped.initCause(problem);
      throw wrapped;
    }
  }
}
