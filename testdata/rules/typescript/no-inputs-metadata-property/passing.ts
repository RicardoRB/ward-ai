import { Component, Directive } from '@angular/core';

@Directive({
  selector: '[appE]',
  hostDirectives: [{ directive: Other, inputs: ['x'] }],
})
export class EDirective {}

@Component({ selector: 'app-e', template: '' })
export class EComponent {
  @Input() name = '';
}

@Component({
  selector: 'app-slider',
  template: '',
  inputs: ['changed', 'disabled: sliderDisabled'],
})
export class SliderComponent extends BaseSlider {}
