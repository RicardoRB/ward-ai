import java.util.Optional;

class T {
    String f(Optional<String> o) {
        if (!o.isPresent()) {
            return o.get();
        }
        return "";
    }

    String g(Optional<String> name) {
        if (name.isEmpty()) {
            log("none");
            return name.get();
        } else {
            return "x";
        }
    }
}
