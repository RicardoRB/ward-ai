import dagger.Module;
import dagger.Provides;

@Module
class Passing {
  @Provides
  Store wrapped(MemoryStore impl) {
    return new CachedStore(impl);
  }

  @Provides
  Store chosen(MemoryStore first, DiskStore second) {
    return first;
  }

  @Provides
  Store none() {
    return null;
  }

  Store plain(MemoryStore impl) {
    return impl;
  }

  // @Provides Store provideStore(MemoryStore impl) { return impl; }
  String note = "@Provides Store provideStore(MemoryStore impl) { return impl; }";
}
