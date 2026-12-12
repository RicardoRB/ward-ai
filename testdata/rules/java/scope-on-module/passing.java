import dagger.Module;
import dagger.Provides;
import javax.inject.Singleton;

@Module
final class CacheModule {
  @Provides
  @Singleton
  static String name() {
    return "cache";
  }
}

@Singleton
final class Holder {}

// @Singleton @Module final class Fake {}
final class Texts {
  String text = "@Singleton @Module final class Fake {}";
}
