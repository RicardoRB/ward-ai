import javax.inject.Inject;
import javax.inject.Named;
import javax.inject.Singleton;

final class Service {
  @Inject @Singleton void setup(Dep dep) {}

  @Inject
  @Named("x")
  void other(Dep dep) {}
}
