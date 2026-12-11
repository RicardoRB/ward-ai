import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '' })
export class AComponent {
  ngOnInit() {}
  reset() {
    this.load();
    other.ngOnInit();
  }
  load() {}
  text = 'this.ngOnInit()';
  // this.ngOnInit();
}
