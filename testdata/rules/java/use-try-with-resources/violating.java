import java.io.InputStream;

final class Closer {
  void drain(InputStream in) throws Exception {
    try {
      in.read();
    } finally {
      in.close();
    }
  }
}

final class Opener {
  private InputStream stream;

  void local(java.io.File file, boolean wanted) throws Exception {
    InputStream stream = wanted ? new java.io.FileInputStream(file) : null;
    try {
      this.stream = null;
    } finally {
      if (stream != null) {
        stream.close();
      }
    }
  }

  void lambda() {
    java.util.function.Consumer<java.io.Reader> drain =
        reader -> {
          try {
            reader.read();
          } catch (java.io.IOException e) {
            throw new java.io.UncheckedIOException(e);
          } finally {
            try {
              reader.close();
            } catch (java.io.IOException e) {
              throw new java.io.UncheckedIOException(e);
            }
          }
        };
  }

  void cast(Object source) throws Exception {
    try {
      source.hashCode();
    } finally {
      ((InputStream) source).close();
    }
  }
}
