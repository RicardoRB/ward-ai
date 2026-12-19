enum Side {
  HEADS,
  TAILS
}

final class Coins {
  String name(Side side) {
    return switch (side) {
      case HEADS -> {
        yield "Heads";
      }
      case TAILS -> "Tails";
    };
  }

  void log(Side side) {
    switch (side) {
      case HEADS -> {
        System.out.println("heads");
      }
      case TAILS -> System.out.println("tails");
    }
  }
}
