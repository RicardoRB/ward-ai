import dagger.Binds;
import dagger.Module;
import dagger.Provides;

@Module
abstract class PrivateModule {
  private PrivateModule() {}

  @Binds
  abstract Foo foo(FooImpl impl);
}

@Module
abstract class MixedModule {
  @Binds
  abstract Foo foo(FooImpl impl);

  @Provides
  static Bar bar() {
    return new Bar();
  }
}

abstract class NotAModule {
  @Binds
  abstract Foo foo(FooImpl impl);
}
// @Module abstract class Commented { @Binds abstract Foo foo(FooImpl impl); }
