@Stateless
class Sample {
  static int counter;
  static final int LIMIT = 1;
  int instance;
}

@jakarta.ejb.Singleton
class QualifiedBean {
  static int counter;
}
