import dagger.Module;
import dagger.Provides;

@Module
class Violating {
  @Provides
  Store provideStore(MemoryStore impl) {
    return impl;
  }
}
