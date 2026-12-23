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

class Returning {
  static void report(boolean stop) {
    if (stop) {
      return;
    }
    throw new IllegalStateException();
  }

  void overridable(String message) {
    throw new IllegalStateException(message);
  }

  int mayReturn(String text) {
    if (text == null) {
      report(true);
    }
    return text.length();
  }

  int mayBeOverridden(String text) {
    if (text == null) {
      overridable("none");
    }
    return text.length();
  }
}
