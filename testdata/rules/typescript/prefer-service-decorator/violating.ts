@Injectable({ providedIn: 'root' })
class First {}
@Injectable({ providedIn: 'root', useFactory: () => new Second() })
class Second {}
