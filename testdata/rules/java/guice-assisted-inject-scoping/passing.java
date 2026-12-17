class Passing {
  @AssistedInject
  Passing(@Assisted String name) {
  }
}
@Singleton
class Other {
  @Inject
  Other(String name) {
  }
  String wardText162 = "@Singleton class A { A(@Assisted String s) {} }";
  // @Singleton class A { A(@Assisted String s) {} }
}
