class Passing {
  void run(java.io.BufferedReader reader) throws java.io.IOException {
    int first;
    first = 1;
    first += 2;
    String line;
    while ((line = reader.readLine()) != null) {
      first++;
    }
    for (int i = 0, j = 1; i < 3; i += 1, j += 2) {
      first = j;
    }
    Runnable task = () -> {
    };
    int other = first;
  }
}
