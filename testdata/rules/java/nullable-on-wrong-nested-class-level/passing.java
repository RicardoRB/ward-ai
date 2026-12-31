import org.jspecify.annotations.Nullable;

class Nested {
  Outer.@Nullable Inner first;
  @Nullable Outer second;
  @Nullable java.util.List<String> third;
}

class Declared {
  @javax.annotation.Nullable Outer.Inner first;

  void take(@jakarta.annotation.Nullable Outer.Inner value) {}
}
