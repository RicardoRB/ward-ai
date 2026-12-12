import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({ selector: 'a-c', template: '', queries: { first: 1 } })
export class AComponent {}

@Directive({ selector: '[b]', queries: { second: 2 } })
export class BDirective {}
