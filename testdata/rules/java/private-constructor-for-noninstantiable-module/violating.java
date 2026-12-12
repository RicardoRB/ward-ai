import dagger.Binds;
import dagger.Module;

@Module
abstract class BindingModule {
  @Binds
  abstract Foo foo(FooImpl impl);
}
