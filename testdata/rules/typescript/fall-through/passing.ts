function name(kind: number): string {
  let label = "";
  switch (kind) {
    case 1:
    case 2:
      label = "two";
      break;
    case 3:
      return "three";
    case 4:
      throw new Error("four");
    case 5:
      label = "five";
    // falls through
    case 6: {
      label = "six";
      break;
    }
    case 7:
      if (label) {
        return label;
      } else {
        break;
      }
    case 9: {
      label = "nine";
      // falls through
    }
    case 10: {
      // falls through
    }
    case 8:
      label = "// no break here";
      break;
    default:
      label = "other";
  }
  return label;
}
