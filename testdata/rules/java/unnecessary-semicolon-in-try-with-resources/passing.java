class Passing {
  void run() throws Exception {
    try (java.io.StringReader reader = new java.io.StringReader("a")) {
      reader.read();
    }
    try (java.io.StringReader first = new java.io.StringReader("a");
        java.io.StringReader second = new java.io.StringReader("b")) {
      first.read();
      second.read();
    }
  }
}
