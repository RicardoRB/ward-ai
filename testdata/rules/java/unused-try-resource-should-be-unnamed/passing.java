class Passing {
  void run() throws Exception {
    try (java.io.StringReader reader = new java.io.StringReader("a")) {
      reader.read();
    }
    try (java.io.StringReader _ = new java.io.StringReader("a")) {
      System.out.println("body");
    }
    try (var reader = new java.io.StringReader("a")) {
      reader.close();
    }
  }
}
