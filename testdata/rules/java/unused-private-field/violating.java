class Fields {
  private int unused;
  private int used;

  int read() {
    return used;
  }
}

@Entity
class Ledger {
  private static long total;
  private transient String cache;
}

@Deprecated
class Old {
  private Long id;
}

@Entity
class Piece {
  private int health;

  static class Part {
    private int weight;
  }
}

@com.example.game.Entity
class Monster {
  private int speed;
}
