export class Props extends Base {
  constructor(private x: number) {
    super(x);
  }
}
export class Priv extends Base {
  private constructor(value: number) {
    super(value);
  }
}
export class Decorated extends Base {
  constructor(@Inject() value: number) {
    super(value);
  }
}
export class Overloaded extends Base {
  constructor(value: number);
  constructor(value: number) {
    super(value);
    this.value = value;
  }
}
export class Widened extends Guarded {
  public constructor() {
    super();
  }
}
export class Opened extends Guarded {
  public constructor(value: number) {
    super(value);
  }
}
class Closed {
  protected constructor(value: number) {}
}
export class Unlocked extends Closed {
  public constructor(value: number) {
    super(value);
  }
}
class Sealed {
  private constructor() {}
}
class Between extends Sealed {}
export class Reopened extends Between {
  public constructor() {
    super();
  }
}
export class Mixed extends mix(Closed) {
  public constructor() {
    super();
  }
}
import { Elsewhere } from "./elsewhere";
class Opened extends Elsewhere {
  public constructor() {
    super();
  }
}
function hide() {
  class Elsewhere {}
  return Elsewhere;
}
class GuardedParent {
  protected constructor(id: number) {}
}
export class Opened extends GuardedParent {
  constructor(id: number) { super(id); }
}
class Shadowed {
  constructor(id: number) {}
}
export function guardedInside() {
  class Shadowed {
    protected constructor(id: number) {}
  }
  return class extends Shadowed {
    constructor(id: number) { super(id); }
  };
}
