import { Component, Directive, Injectable, Pipe, Output, HostBinding, HostListener, Attribute, EventEmitter, forwardRef, ViewEncapsulation } from '@angular/core';

@Component({
  selector: 'a-c',
  templateUrl: './a.component.html',
  styleUrls: ['./a.css', '../b.css'],
})
export class AComponent {}

@Component({ selector: 'b-c', template: '', styleUrl: '../c.css' })
export class BComponent {}

const other = { templateUrl: 'a.html' };
const text = "templateUrl: 'a.html'";
// templateUrl: 'a.html'
