@Injectable()
class A {}
@Injectable({ providedIn: 'platform' })
class B {}
@Injectable({ providedIn: 'root', useClass: Impl })
class C {}
@Injectable({ providedIn: 'root', deps: [A] })
class D {}
@Service()
class E {}
// @Injectable({ providedIn: 'root' }) in a comment
const text = "@Injectable({ providedIn: 'root' })";

@Injectable({ providedIn: 'root' })
export class Legacy {
  constructor(private readonly http: Http) {}
}

@Injectable({ providedIn: 'root', useFactory: makeClock })
export class Clock {}

@Injectable({ providedIn: 'root', useFactory: () => new Second() })
class Second {}
