import com.google.inject.Inject;
import com.google.inject.name.Named;

final class First {
  @Inject(optional = true) Dep dep;

  @Inject(optional = false) First(Dep dep) {}
}

final class Second {
  @Inject Second(@Named("a") Dep dep) {}

  @Named("b") Second() {}

  // @Inject(optional = true) Second(int x) {}
  static final String TEXT = "@Inject(optional = true) Second(int x)";
}
