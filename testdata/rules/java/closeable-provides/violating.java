import com.google.inject.AbstractModule;
import com.google.inject.Provides;

final class FileModule extends AbstractModule {
  @Provides
  FileOutputStream stream() throws IOException {
    return new FileOutputStream("/tmp/out");
  }

  @Provides @Singleton Reader reader() { return openReader(); }
}
