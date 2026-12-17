import java.util.Optional;

class T {
    void f(Optional<String> name) {
        name.ifPresent(v -> use(name.get()));
        name.ifPresentOrElse(v -> use(name.get()), () -> none());
    }
}
