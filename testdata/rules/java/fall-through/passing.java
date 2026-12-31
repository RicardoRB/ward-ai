final class Falls {
  int pick(final int value) {
    int result = 0;
    switch (value) {
      case 1:
      case 2:
        result = 2;
        break;
      case 3:
        return 3;
      default:
        throw new IllegalStateException();
    }
    return result;
  }

  int meant(final int value) {
    int total = 0;
    switch (value) {
      case 1: {
        total = 1;
        break;
      }
      case 2:
        total += 2;
        // falls-through
      case 3:
        total += 3;
        /* fall through */
      case 4:
        total += 4;
        // fallthru
      default:
        total += 5;
    }
    return total;
  }
}

final class BranchesEnd {
  int route(final int kind, final boolean flag) {
    switch (kind) {
      case 1:
        if (flag) {
          return 10;
        } else {
          log("other");
          return 11;
        }
      case 2:
        if (flag) {
          throw new IllegalStateException();
        } else if (kind > 5) {
          return 3;
        } else {
          return 4;
        }
      default:
        return 0;
    }
  }

  void log(final String text) {}
}

final class NeverComplete {
  void loops(final int kind, int count) {
    switch (kind) {
      case 1:
        while (true) {}
      case 2:
        for (;;) {}
      case 3:
        for (; true; ) {}
      case 4:
        do {
          count++;
        } while (true);
      case 5:
        {
          count++;
          while (true) {
            for (int i = 0; i < count; i++) {
              break;
            }
            switch (count) {
              case 0:
                break;
              default:
                count--;
            }
          }
        }
      case 6:
        retry:
        while (true) {
          continue retry;
        }
      default:
        break;
    }
  }
}
