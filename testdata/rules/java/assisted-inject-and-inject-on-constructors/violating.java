import com.google.inject.Inject;
import com.google.inject.assistedinject.AssistedInject;

class Violating {
  @Inject
  Violating(Service service) {}

  @AssistedInject
  Violating(Service service, String name) {}
}
