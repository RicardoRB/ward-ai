@Component({
  selector: "app-a",
  imports: [],
  template: "",
  styles: [],
})
class A {}

@Component({
  selector: "app-b",
  unknownKey: 1,
  template: "",
})
class B {}

@Injectable({ providedIn: "root" })
class S {}

@Other({ z: 1, a: 2 })
class O {}

class Plain {
  @Input() b = 1;
}
