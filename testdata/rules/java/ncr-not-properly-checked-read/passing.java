import java.io.InputStream;
import java.io.Reader;

class Sample {
  byte first(InputStream in) throws Exception {
    int b = in.read();
    if (b < 0) {
      return 0;
    }
    return (byte) b;
  }

  int wide(Reader reader) throws Exception {
    return (int) reader.read();
  }

  byte unrelated(Source source) {
    return (byte) source.read();
  }

  byte buffer(InputStream in, byte[] buf) throws Exception {
    return (byte) in.read(buf);
  }

  interface Source {
    int read();
  }
}
