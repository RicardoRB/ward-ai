import java.util.List;

class Sample {
    /**
     * Uses {@link List} and later {@link java.util.List} and {@linkplain List}.
     * Also {@link #run()}, then {@link #run()} again.
     */
    void run() {}
}

class Again {
  /** Uses {@link java.util.List}, {@code x} and {@link List}. */
  void again() {}
}

class Nested {
  /** Uses {@link Map.Entry} and {@link java.util.Map.Entry}. */
  void entries() {}
}
