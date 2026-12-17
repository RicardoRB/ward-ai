import { Injectable, Input, HostListener, Pipe } from '@angular/core';

@Injectable()
export class Store {
  @Input() name: string;
}

@Pipe({ name: 'p' })
export class PPipe {
  @HostListener('click') onClick() {}
}
