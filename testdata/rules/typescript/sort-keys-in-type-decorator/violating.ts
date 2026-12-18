@Component({
  template: "",
  selector: "app-a",
  imports: [],
})
class A {}

@Injectable({
  useClass: B,
  providedIn: "root",
})
class B {}

@NgModule({ declarations: [], imports: [] })
class M {}

@Pipe({ pure: true, name: "p" })
class P {}

@Directive({ providers: [], selector: "[a]" })
class D {}
