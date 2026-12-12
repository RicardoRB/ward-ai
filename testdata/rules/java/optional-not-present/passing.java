import java.util.Optional;

class T {
    String f(Optional<String> o) {
        if (o.isPresent()) {
            return o.get();
        }
        return "";
    }

    String g(Optional<String> o, Optional<String> other) {
        if (!o.isPresent()) {
            return other.get();
        }
        if (!o.isPresent()) {
            // o.get()
            String s = "o.get()";
            return s;
        }
        if (o.isEmpty()) {
            o = other;
            return o.get();
        }
        if (!o.isPresent()) {
            throw new IllegalStateException();
        }
        return o.get();
    }
}
