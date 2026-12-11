final class Parser {
  void parse(String text) {
    try {
      System.out.println(text);
    } catch (IllegalStateException e) {
      System.out.println(e);
    }
  }
}

class Cleaner {
  void fetch(java.io.Closeable res, boolean bad) throws java.io.IOException {
    try {
      if (bad) throw new java.io.IOException("bad");
    } catch (java.io.IOException e) {
      res.close();
      throw e;
    }
  }
}
