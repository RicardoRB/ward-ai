import { Component } from '@angular/core';

@Component({ selector: 'a-c', template: '' })
export class AComponent {
  ngOnInit() {}
  ngOnDestroy(): void {}
  onClick = () => {};
  note = 'ngOnInit = () => {}';
  // ngOnInit = () => {};
  text = `ngOnInit = () => {}`; // ward #1032
}
