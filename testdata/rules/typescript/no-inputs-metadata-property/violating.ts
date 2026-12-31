import { Component } from '@angular/core';

@Component({
  selector: 'app-d',
  template: '',
  inputs: ['name'],
})
export class DComponent {}

@Component({
  selector: 'app-own',
  template: '',
  inputs: ['changed', 'own'],
})
export class OwnComponent extends BaseSlider {
  own = 1;
}
