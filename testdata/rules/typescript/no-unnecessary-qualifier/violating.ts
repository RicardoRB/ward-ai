enum Level {
  Low,
  High = Level.Low + 1,
}

namespace Shapes {
  export type Size = number;
  export const unit = 1;
  const width: Shapes.Size = Shapes.unit;
}
