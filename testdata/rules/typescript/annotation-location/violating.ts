@Component({ selector: 'app' }) export class First {
  @Output()
  changed = 1;
}
class Grid {
  @Input @Hidden name = "";
}
