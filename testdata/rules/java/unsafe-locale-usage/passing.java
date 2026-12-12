import java.util.Locale;

class T {
    Locale f(String tag) {
        return Locale.forLanguageTag(tag);
    }

    Locale g() {
        return Locale.ROOT;
    }

    Locale h() {
        return Locale.getDefault();
    }

    // new Locale("en")
    String s = "new Locale(\"en\")";
}
