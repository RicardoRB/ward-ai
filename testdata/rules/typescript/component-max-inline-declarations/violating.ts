import { Component } from '@angular/core';

@Component({
  selector: 'app-card',
  template: `
    <section>
      <h2>Title</h2>
      <p>Body</p>
    </section>
  `,
  styles: [
    `
      :host {
        display: block;
      }
    `,
  ],
})
export class CardComponent {}
