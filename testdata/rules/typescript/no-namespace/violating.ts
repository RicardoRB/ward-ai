namespace Util {
  export const x = 1;
}

interface Tally {
  total: number;
}
namespace Tally {
  export const zero = 0;
}

namespace Plain {
  export type Id = string;
}
declare namespace Outside {
  export const value: number;
}
