import java.io.InputStream;
import java.io.Reader;

class Sample {
  byte first(InputStream in) throws Exception {
    return (byte) in.read();
  }

  char next(Reader reader) throws Exception {
    char c = (char) reader.read();
    return c;
  }

  byte wrapped(InputStream in) throws Exception {
    return (byte) (in.read());
  }
}
