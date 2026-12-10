// passes
final class Check {
  int test(String text, boolean flag) {
    if (text == null) {
      return 0;
    }
    return text.length();
  }

  int other(String text, boolean flag) {
    if (text == null) {
      flag = false;
    }
    if (flag) {
      return text.length();
    }
    return 0;
  }
}

final class Builder {
  record Message(String text) {}

  Message build(String type) {
    Message message = null;
    if (type.equals("a")) {
      message = new Message("a");
    } else if (type.equals("b")) {
      message = new Message("b");
    }
    if (message == null) {
      throw new IllegalArgumentException("unsupported");
    }
    return new Message(message.text());
  }
}
