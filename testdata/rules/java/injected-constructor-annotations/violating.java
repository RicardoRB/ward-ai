import com.google.inject.Inject;
import com.google.inject.name.Named;

final class First {
  @Inject(optional = true) First(Dep dep) {}
}

final class Second {
  @Inject
  @Named("a")
  Second(Dep dep) {}
}
