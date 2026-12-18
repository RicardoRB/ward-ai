class Sender {
  void send(String to, String body) {}

  void send(String to, int retries, String body) {}

  void copy(String from, String to) {}

  void copy(String to, String from, int mode) {}
}
