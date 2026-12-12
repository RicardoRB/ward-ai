import com.google.inject.AbstractModule;
import com.google.inject.Provides;

final class FileModule extends AbstractModule {
  @Provides
  String name() {
    return "out";
  }

  @Provides Supplier<InputStream> input() { return this::open; }

  InputStream plain() { return open(); }

  // @Provides Reader reader() { return openReader(); }
  static final String TEXT = "@Provides Reader reader()";
}
