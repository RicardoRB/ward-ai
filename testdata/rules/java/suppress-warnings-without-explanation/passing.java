import java.util.List;

class Casts {
    @SuppressWarnings("unchecked") // the caller passes a List<String>
    List<String> names(Object value) {
        return (List<String>) value;
    }

    // The list is only read as strings.
    @SuppressWarnings("unchecked")
    List<String> above(Object value) {
        return (List<String>) value;
    }

    /* the cast is checked by the caller */
    @SuppressWarnings("unchecked")
    List<String> block(Object value) {
        return (List<String>) value;
    }

    @Deprecated
    List<String> other(Object value) {
        return null;
    }

    String text() {
        return "@SuppressWarnings(\"unchecked\")";
    }
}
