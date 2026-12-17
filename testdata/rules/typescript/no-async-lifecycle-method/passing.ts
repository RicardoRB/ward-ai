import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '' })
export class AComponent {
  ngOnInit() {}
  async load() {}
  text = 'async ngOnInit() {}';
  // async ngOnInit() {}
}
