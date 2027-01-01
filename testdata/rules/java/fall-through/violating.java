final class Falls {
  int pick(final int value) {
    int result = 0;
    switch (value) {
      case 1:
        result = 1;
      case 2:
        result = 2;
        break;
      default:
        result = 3;
    }
    return result;
  }

  int open(final int value) {
    int total = 0;
    switch (value) {
      case 1: {
        total = 1;
      }
      case 2:
        // adds two
        total += 2;
        break;
      default:
        break;
    }
    return total;
  }
}

final class BranchesFall {
  int route(final int kind, final boolean flag) {
    int result = 0;
    switch (kind) {
      case 1:
        if (flag) {
          return 10;
        } else {
          result = 11;
        }
      case 2:
        if (flag) {
          return 3;
        }
      default:
        break;
    }
    return result;
  }
}

final class CompletesNormally {
  void loops(final int kind, int count) {
    switch (kind) {
      case 1:
        while (true) {
          if (count > 0) {
            break;
          }
          count++;
        }
      case 2:
        here:
        for (;;) {
          switch (count) {
            case 0:
              break here;
            default:
              count--;
          }
        }
      case 3:
        while (count > 0) {
          count--;
        }
      case 4:
        block:
        {
          while (true) {
            break block;
          }
        }
      default:
        break;
    }
  }
}

class LoopsThatEnd {
  void f(int k, boolean done) {
    switch (k) {
      case 1: // BAD
        outer:
        while (true) {
          for (int i = 0; i < k; i++) {
            break outer;
          }
        }
      case 2:
        go();
    }
  }
}
