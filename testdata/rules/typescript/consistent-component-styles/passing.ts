@Component({
  selector: 'app-a',
  styles: ':host { display: block; }',
})
class A {}
@Component({
  selector: 'app-b',
  styleUrl: './b.component.css',
})
class B {}
@Directive({
  selector: '[appC]',
  styles: ['not a component'],
})
class C {}
// @Component({ styles: ['a'], styleUrls: ['./a.css'] }) in a comment
const text = "@Component({ styles: ['a'], styleUrls: ['./a.css'] })";
