import java.io.ByteArrayOutputStream;
import java.nio.channels.FileChannel;

final class Sink {
  private final ByteArrayOutputStream buffer = new ByteArrayOutputStream();

  boolean filled() {
    return buffer.size() > 0;
  }

  boolean written(FileChannel channel) throws Exception {
    return channel.size() != 0;
  }

  boolean scratchEmpty() {
    ByteArrayOutputStream scratch = new ByteArrayOutputStream();
    return scratch.size() == 0;
  }
}
