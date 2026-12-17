final class Passing {
  Thread run() {
    return new Thread(() -> {});
  }
  String wardText103 = "new Thread(new Thread(r))";
  // new Thread(new Thread(r));
}
