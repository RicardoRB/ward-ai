import dagger.Module;
import dagger.Provides;
import javax.inject.Singleton;

@Singleton
@Module
final class CacheModule {
  @Provides
  static String name() {
    return "cache";
  }
}
