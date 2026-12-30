package app.text;

import java.util.ArrayList;

class Style {
  protected String separator() {
    return ",";
  }

  String suffix() {
    return "";
  }

  public void reset() {}
}

final class Standard extends Style {
  @Override
  public String separator() {
    return super.separator();
  }

  @Override
  protected String suffix() {
    return super.suffix();
  }

  @Deprecated
  @Override
  public void reset() {
    super.reset();
  }
}

final class Sealed extends Style {
  @Override
  public final void reset() {
    super.reset();
  }
}

final class Locked extends Style {
  @Override
  public synchronized void reset() {
    super.reset();
  }
}

final class Window extends ArrayList<String> {
  @Override
  protected void removeRange(int from, int to) {
    super.removeRange(from, to);
  }
}

final class Copyable {
  @Override
  public Object clone() throws CloneNotSupportedException {
    return super.clone();
  }
}

final class Registry {
  static class ClassLoader {
    public Class<?> findClass(String name) {
      return null;
    }
  }
}

final class Loader extends ClassLoader {
  @Override
  public Class<?> findClass(String name) throws ClassNotFoundException {
    return super.findClass(name);
  }
}

final class Callers {
  Thread start() {
    return new Thread() {
      @Override
      public void run() {
        super.run();
      }
    };
  }
}

class Printer {
  public void print(Object value) {}
}

final class TextPrinter extends Printer {
  public void print(String value) {
    super.print(value);
  }
}

final class Items extends ArrayList<Object> {
  public boolean add(String item) {
    return super.add(item);
  }
}
