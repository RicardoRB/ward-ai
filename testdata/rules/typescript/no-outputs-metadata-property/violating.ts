import { Component } from '@angular/core';

@Component({
  selector: 'app-f',
  template: '',
  outputs: ['change'],
})
export class FComponent {}

@Component({
  selector: 'app-own',
  template: '',
  outputs: ['changed', 'own'],
})
export class OwnComponent extends BaseSlider {
  own = 1;
}
