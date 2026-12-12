@Module
abstract class BindingModule {
  @Binds
  abstract Foo foo(FooImpl impl);
}
