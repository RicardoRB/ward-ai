class Violating {
  void run() throws Exception {
    try (java.io.StringReader reader = new java.io.StringReader("a")) {
      System.out.println("body");
    }
  }
}
