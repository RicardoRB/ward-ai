@Component({})
class MyComponent {
  protected readonly pageTitle = `Dashboard ${this.fullName}`;
  private get fullName() {
    return this.userService.name;
  }
  private readonly userService = inject(UserService);
}

@Injectable()
class MyService {
  private count = 0;
  private readonly http = inject(HttpClient);
  doThing() {}
  private readonly strategy = cond ? inject(Primary) : inject(Fallback);
}

@Directive({})
class MyDirective {
  constructor() {}
  private readonly service = inject(MyService);
}
