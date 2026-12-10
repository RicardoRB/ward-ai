final class Check {
  int test(String text, boolean flag) {
    if (text == null) {
      flag = false;
    }
    return text.length();
  }
}

final class Unguarded {
  record Message(String text) {}

  Message build(String type) {
    Message message = null;
    if (type.equals("a")) {
      message = new Message("a");
    } else if (type.equals("b")) {
      message = new Message("b");
    }
    return new Message(message.text());
  }
}
