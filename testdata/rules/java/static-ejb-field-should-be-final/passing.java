import jakarta.inject.Singleton;

class Sample {
  static int counter;
}

@Stateless
class Other {
  static final int LIMIT = 1;
  int instance;
}

@jakarta.inject.Singleton
class QualifiedInjected {
  static volatile boolean initialized;
}

@Singleton
class ImportedInjected {
  static volatile boolean initialized;
}
