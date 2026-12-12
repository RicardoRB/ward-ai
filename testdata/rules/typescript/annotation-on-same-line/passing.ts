@Component({ selector: 'app' }) export class First {
  @Input() name = '';
  @Output() changed = 1;
}

// @Input()
// name = '';
export const text = '@Input()\nname = "";';
