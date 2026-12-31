@Component({ selector: 'app' })
export class First {
  @Input()
  name = '';

  @Output()
  changed = 1;

  constructor(token) {}
}

// @Input() name = '';
export const text = '@Input() name = "";';
export class Inline {
  @Input() name = '';
}
