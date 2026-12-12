import java.util.Optional;

class T {
    void f(Optional<String> name, Optional<String> other) {
        name.ifPresent(v -> use(v));
        name.ifPresent(v -> use(other.get()));
        name.ifPresent(this::use);
        // name.ifPresent(v -> use(name.get()));
        String s = "name.ifPresent(v -> use(name.get()))";
        use(name.get());
    }
}
