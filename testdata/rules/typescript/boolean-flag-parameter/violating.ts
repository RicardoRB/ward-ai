export function render(compact: boolean, name: string): string {
  return compact ? name : name.toUpperCase();
}

export function paint(items: string[], dense = false): void {
  if (dense) {
    console.log(items.join(""));
  }
}

export default function toggle(on: boolean): void {
  if (!on) {
    return;
  }
  console.log("on");
}

export class Panel {
  show(visible: boolean): void {
    if (visible) {
      console.log("show");
    }
  }

  protected hide(animated?: boolean): void {
    if (!animated) {
      console.log("hide");
    }
  }

  static build(strict: boolean): Panel {
    return strict ? new Panel() : new Panel();
  }

  refresh(): void {
    this.show(true);
  }
}

class Local {
  public run(force: boolean): void {
    if (!!force) {
      console.log("run");
    }
  }
}

render(true, "name");
paint([], true);
toggle(false);
const panel = new Panel();
panel.hide(false);
Panel.build(true);
new Local().run(true);
