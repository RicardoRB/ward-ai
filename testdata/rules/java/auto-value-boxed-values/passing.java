@AutoValue
abstract class Card {
    abstract int rank();

    @Nullable
    abstract Boolean open();

    abstract String name();

    // abstract Integer note();
    String text = "abstract Integer note();";

    @AutoValue.Builder
    abstract static class Builder {
        abstract Integer rank();
    }
}

abstract class Plain {
    abstract Integer rank();
}
