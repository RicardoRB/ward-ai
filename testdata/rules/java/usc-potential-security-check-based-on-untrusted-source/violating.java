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

public class Builders {
  public String text(StringBuilder text) {
    if (!text.toString().isEmpty()) {
      return AccessController.doPrivileged((PrivilegedAction<String>) () -> text.toString());
    }
    return null;
  }

  public String foreign(Box box) {
    if (!box.name().isEmpty()) {
      return AccessController.doPrivileged((PrivilegedAction<String>) () -> box.name());
    }
    return null;
  }

  public String overridden(Wrapped wrapped) {
    if (!wrapped.value().isEmpty()) {
      return AccessController.doPrivileged((PrivilegedAction<String>) () -> wrapped.value());
    }
    return null;
  }

  public String mutable(Holder holder) {
    if (!holder.toString().isEmpty()) {
      return AccessController.doPrivileged((PrivilegedAction<String>) () -> holder.toString());
    }
    return null;
  }

  public String counter(Counter counter) {
    if (!counter.label().isEmpty()) {
      return AccessController.doPrivileged((PrivilegedAction<String>) () -> counter.label());
    }
    return null;
  }

  public static final class Box {
    String name() {
      return System.getProperty("box");
    }
  }

  public record Wrapped(String value) {
    public String value() {
      return System.getProperty("wrapped");
    }
  }

  public record Holder(StringBuilder text) {}

  public enum Counter {
    ONE;

    private int count;

    String label() {
      return "n";
    }
  }
}
