import org.jspecify.annotations.Nullable;

class Box<@Nullable T> {
  <@Nullable U> void use(U value) {}
}
