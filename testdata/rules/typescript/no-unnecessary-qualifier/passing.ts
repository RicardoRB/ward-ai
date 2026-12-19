enum Level {
  Low,
  High = Low + 1,
}

const outside = Level.High;

namespace Shapes {
  export type Size = number;
  export const unit = 1;
  const width: Size = unit;
  function shadowed(unit: number) {
    return Shapes.unit + unit;
  }
  export namespace Inner {
    export const unit = 2;
    const other = Shapes.unit;
  }
}

const used: Shapes.Size = Shapes.unit;
