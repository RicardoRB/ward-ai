enum Side {
  HEADS,
  TAILS
}

final class Coins {
  String name(Side side) {
    return switch (side) {
      case HEADS -> {
        String text = "Heads";
        yield text.trim();
      }
      case TAILS -> "Tails";
    };
  }

  int count(Side side) {
    switch (side) {
      case HEADS -> {
        return 1;
      }
      case TAILS -> {
        int total = 2;
        System.out.println(total);
        return total;
      }
    }
    return 0;
  }

  void log(Side side) {
    switch (side) {
      case HEADS -> {
        System.out.println("heads");
        System.out.println("again");
      }
      case TAILS -> System.out.println("tails");
    }
  }
}
