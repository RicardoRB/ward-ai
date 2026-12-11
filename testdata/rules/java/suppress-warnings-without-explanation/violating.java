import java.util.List;

class Casts {
    @SuppressWarnings("unchecked")
    List<String> names(Object value) {
        return (List<String>) value;
    }

    @SuppressWarnings({"rawtypes", "unchecked"})
    List raw(Object value) {
        // this comment is two lines above

        return (List) value;
    }

    /** Documents the method. */
    @java.lang.SuppressWarnings("unchecked")
    List<String> qualified(Object value) {
        return (List<String>) value;
    }
}
