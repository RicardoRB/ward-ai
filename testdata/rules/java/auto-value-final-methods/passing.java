@AutoValue
abstract class Card {
    abstract int rank();

    @Override
    public final String toString() {
        return "card";
    }

    @Memoized
    @Override
    public int hashCode() {
        return 1;
    }

    // public String toString() { return ""; }
    String text = "public String toString() { return \"\"; }";
}

class Plain {
    @Override
    public String toString() {
        return "plain";
    }
}
