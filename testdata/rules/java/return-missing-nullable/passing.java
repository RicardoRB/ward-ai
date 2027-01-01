import org.jspecify.annotations.NullMarked;
import org.jspecify.annotations.Nullable;

@NullMarked
class Lookup {
  @Nullable String find(String key) {
    return key.isEmpty() ? null : key;
  }

  String name() {
    Runnable r = () -> {
      return;
    };
    Object o = new Object() {
      Object make() {
        return null;
      }
    };
    // return null; in a comment
    String text = "return null;";
    return text;
  }

  void nothing() {
    return;
  }

  int number() {
    return 0;
  }

  @Nullable String bare() {
    return null;
  }

  private void refuse() {
    throw new IllegalStateException();
  }

  static void reject() {
    throw new IllegalStateException();
  }

  final void fail() {
    throw new IllegalStateException();
  }

  String afterPrivate() {
    refuse();
    return null;
  }

  String afterStatic() {
    Lookup.reject();
    return null;
  }

  String afterFinal() {
    fail();
    return null;
  }

  String afterThis() {
    this.fail();
    return null;
  }

  String inSwitch(int kind) {
    switch (kind) {
      case 0:
        fail();
        return null;
      default:
        return "one";
    }
  }

  String inArrowSwitch(int kind) {
    switch (kind) {
      case 0 -> {
        this.fail();
        return null;
      }
      default -> {
        return "one";
      }
    }
  }

  String later(String key) {
    reject();
    if (key.isEmpty()) {
      return null;
    }
    return key;
  }
}

final class Sealed {
  void stop() {
    throw new IllegalStateException();
  }

  String afterStop() {
    stop();
    return null;
  }

  static String afterStopOfAnother(Sealed other) {
    other.stop();
    return null;
  }
}
