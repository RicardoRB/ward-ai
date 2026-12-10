final class Check {
  int depth(int n) {
    if (n == 0) {
      return 0;
    }
    return depth(n - 1) + 1;
  }
  record Address(String city) {}

  record Customer(String name, Address address) {}

  static Customer newCustomer(String n, Address a) {
    return new Customer(n, a);
  }

  String pad(String text) {
    return pad(text, 2);
  }

  String pad(String text, int width) {
    return pad(text, width, ' ');
  }

  String pad(String text, int width, char fill) {
    return text + width + fill;
  }

  int size(String text) {
    return size(text.toCharArray());
  }

  int size(char[] text) {
    return text.length;
  }

  String merge(int first, int second) {
    return merge(String.valueOf(first), String.valueOf(second));
  }

  String merge(String... parts) {
    return String.join(",", parts);
  }

  String join(String first, String second, String third) {
    return join(first, second);
  }

  String join(String first, String... rest) {
    return first + rest.length;
  }
}

class Cleaner extends Base {
  void cleanup(int attempts) {
    cleanup("some_other_db");
  }

  void flag(String name) {
    flag(true);
  }
}

class Base {
  void cleanup(String name) {}

  void flag(boolean on) {}
}

class Store extends Parent {
  void remove(String key) {
    remove(key.getBytes());
  }
}

class Parent {
  void remove(byte[] raw) {}
}
