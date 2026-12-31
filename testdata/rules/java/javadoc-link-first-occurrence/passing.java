import java.util.List;
import java.util.Map;

class Sample {
    /**
     * Uses {@link List} and {@link Map}, and {@link #run()} and {@link #stop()}.
     */
    void run() {}

    /**
     * Another comment links {@link List} again, which is fine.
     */
    void stop() {}
}

class TwoTypes {
  /** Uses {@link java.util.List} and {@link java.awt.List}. */
  void two() {}

  /** Write {@code {@link Integer}} and then {@link Integer}, or {@literal {@link Integer}}. */
  void literal() {}
}
