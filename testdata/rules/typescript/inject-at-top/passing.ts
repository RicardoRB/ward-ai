class PlainClass {
  private get userName() {
    return this.userService.name;
  }
  private readonly userService = inject(UserService);
}

@Component({})
class First {
  static readonly DEFAULT = "default";
  private readonly userService = inject(UserService);
  private readonly router = inject(Router);
  protected readonly pageTitle = `Dashboard ${this.userService.name}`;
  doThing() {}
}

@Injectable()
class Lazy {
  private readonly factory = () => inject(UserService);
  private readonly other = function () {
    return inject(UserService);
  };
  build() {
    return inject(HttpClient);
  }
}

@Directive({})
class Optional {
  private readonly logger = inject(LoggerService, { optional: true }) ?? noopLogger;
  private count = 0;
}
