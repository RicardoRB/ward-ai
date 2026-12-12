@Component({ selector: 'app' }) export class First {
  @Input() name = '';
  @Output()
  changed = 1;
}
