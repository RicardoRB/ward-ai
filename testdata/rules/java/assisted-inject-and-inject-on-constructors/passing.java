import com.google.inject.Inject;
import com.google.inject.assistedinject.AssistedInject;

class OnlyAssisted {
  @AssistedInject
  OnlyAssisted(Service service, String name) {}

  @AssistedInject
  OnlyAssisted(Service service) {}
}

class OnlyInject {
  @Inject
  OnlyInject(Service service) {}

  OnlyInject(Service service, String name) {}
}

class Mentions {
  // @Inject Mentions() {} @AssistedInject Mentions(String name) {}
  String note = "@Inject @AssistedInject";
}
