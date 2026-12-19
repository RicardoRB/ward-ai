import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '' })
export class AComponent {}

@Directive({ selector: '[b]' })
export class BDirective {}

class Plain {}
const text = '@Component() class AWidget {}';
// @Component() class AWidget {}
