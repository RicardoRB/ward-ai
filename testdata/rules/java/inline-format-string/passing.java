import java.util.Locale;

class Messages {
    private static final String SHARED = "Cannot read %s";
    private static final String PLAIN = "no placeholders";
    static final String PUBLIC = "Visible %s";
    private static final String TWICE = "Seen %s";
    private final String instance = "Instance %s";

    String first(String name) {
        return String.format(SHARED, name);
    }

    String second(String name) {
        return String.format(Locale.ROOT, SHARED, name);
    }

    String third() {
        return String.format(PLAIN);
    }

    String fourth(String name) {
        return String.format(PUBLIC, name);
    }

    String fifth(String name) {
        return String.format(TWICE, name) + TWICE.length();
    }

    String sixth(String name) {
        return String.format(instance, name);
    }

    String text() {
        // String.format(SHARED)
        return "String.format(SHARED)";
    }
}
