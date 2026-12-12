import java.util.Locale;

class T {
    Locale f(String tag) {
        return new Locale(tag);
    }

    Locale g() {
        return Locale.of("en", "AU");
    }
}
