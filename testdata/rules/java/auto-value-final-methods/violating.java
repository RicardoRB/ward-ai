@AutoValue
abstract class Card {
    abstract int rank();

    @Override
    public String toString() {
        return "card";
    }

    @Override
    public int hashCode() {
        return 1;
    }
}
