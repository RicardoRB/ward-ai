import java.io.InputStream;

class Counting extends InputStream {
  private int next;

  @Override
  public int read() {
    return next++ % 256;
  }
}
