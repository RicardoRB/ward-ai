@Injectable({ providedIn: 'root' })
class First {}

@Injectable({ providedIn: 'root' })
export class Empty {
  constructor() {}
  load(url: string) {}
}
