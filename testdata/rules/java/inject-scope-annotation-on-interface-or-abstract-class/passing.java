package demo;

// @Singleton belongs on the implementation
@Singleton
final class Impl implements Registry {
  static final String TEXT = "@Singleton";
}

interface Registry {}

@Deprecated
abstract class Base {}
