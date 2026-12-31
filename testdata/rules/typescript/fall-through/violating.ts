function name(kind: number): string {
  let label = "";
  switch (kind) {
    case 1:
      label = "one";
    case 2:
      label += "two";
      break;
    case 3: {
      label = "three";
    }
    case 4:
      if (label) {
        return label;
      }
    case 5: {
      // falls through
      label = "five";
    }
    case 6:
      label = "six";
      {
        // falls through
      }
    default:
      label = "other";
  }
  return label;
}
