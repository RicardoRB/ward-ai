import javax.inject.Inject;
import javax.inject.Named;
import javax.inject.Singleton;

@Singleton
final class Service {
  @Inject void plain(@Named("x") Dep dep) {}

  @Inject @Named("x") Dep field;

  @Inject @Singleton Service() {}

  @Singleton void notInjected() {}

  // @Inject @Singleton void commented() {}
  static final String TEXT = "@Inject @Singleton void setup()";
}
