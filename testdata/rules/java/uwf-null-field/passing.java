final class Box {
  private String label = null;

  void set() {
    label = "x";
  }

  String show() {
    return label;
  }
}

class Qualified {
  private volatile String user;

  void reset() {
    user = null;
  }

  void login(String name, java.util.List<Runnable> actions) {
    actions.add(() -> {
      Qualified.this.user = name;
    });
  }

  int length() {
    return user == null ? 0 : user.length();
  }
}
