@Component({ selector: 'app' })
export class First {
  @Input()
  name = '';

  @Output()
  changed = 1;

  constructor(@Inject(TOKEN) private readonly token: string) {}
}

// @Input() name = '';
export const text = '@Input() name = "";';
class Panel {
  @Input name = "";
  @HostListener() onClick() {}
}
export class Inline {
  @Input() name = '';
}
