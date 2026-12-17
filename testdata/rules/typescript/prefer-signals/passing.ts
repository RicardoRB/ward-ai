import { Component, input, output, viewChild, HostListener } from '@angular/core';

@Component({ selector: 'app-a', template: '' })
export class A {
  name = input('');
  done = output<void>();
  box = viewChild('box');

  @HostListener('click') clicked() {}
}

// @Input() name = '';
const quoted1032 = "@Input() name = '';";
const templated1032 = `@Input() name = '';`; // ward #1032
