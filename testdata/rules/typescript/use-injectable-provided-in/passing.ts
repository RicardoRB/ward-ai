import { Injectable } from '@angular/core';

@Injectable({ providedIn: 'root' })
export class AService {}

@Injectable({ providedIn: 'platform', useFactory: () => 1 })
export class BService {}

const text = '@Injectable()';
// @Injectable()
