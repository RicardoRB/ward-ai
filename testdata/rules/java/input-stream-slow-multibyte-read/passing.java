import java.io.InputStream;

class Bulk extends InputStream {
  @Override
  public int read() {
    return 0;
  }

  @Override
  public int read(byte[] buffer, int offset, int length) {
    return length;
  }
}

class Other {
  // class Slow extends InputStream { public int read() { return 0; } }
  String text = "class Slow extends InputStream";

  int read() {
    return 0;
  }
}

class Reader2 extends java.io.Reader {
  public int read() {
    return 0;
  }

  public int read(char[] buffer, int offset, int length) {
    return 0;
  }

  public void close() {}
}

abstract class Delegating extends InputStream {
  @Override
  public abstract int read();
}
