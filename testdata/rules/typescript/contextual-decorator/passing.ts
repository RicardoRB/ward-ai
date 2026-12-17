import { Component, Injectable, Input, Directive, HostListener } from '@angular/core';

@Component({ selector: 'a-c', template: '' })
export class AComponent {
  @Input() name: string;
}

@Directive({ selector: '[d]' })
export class DDirective {
  @HostListener('click') onClick() {}
}

@Injectable()
export class Plain {
  name = '@Input() name: string';
  // @Input() name: string;
  tpl = `@Input() name: string`; // ward #1032
}
