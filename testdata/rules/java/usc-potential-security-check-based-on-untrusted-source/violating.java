import java.io.File;
import java.security.AccessController;
import java.security.PrivilegedAction;

public class Reader {
  public String read(File file) {
    if (!file.getName().isEmpty()) {
      return AccessController.doPrivileged((PrivilegedAction<String>) () -> file.getName());
    }
    return null;
  }
}

public class Boxed {
  public String name(Box box) {
    if (!box.name().isEmpty()) {
      return AccessController.doPrivileged((PrivilegedAction<String>) () -> box.name());
    }
    return null;
  }

  public static class Box {
    String name() {
      return "a";
    }
  }
}

public class Chosen {
  public String name(Mode mode) {
    if (!mode.label().isEmpty()) {
      return AccessController.doPrivileged((PrivilegedAction<String>) () -> mode.label());
    }
    return null;
  }

  public enum Mode {
    PLAIN {
      @Override
      String label() {
        return "b";
      }
    };

    String label() {
      return "a";
    }
  }
}
