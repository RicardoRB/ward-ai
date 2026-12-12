import { Component } from '@angular/core';

@Component({
  selector: 'app-card',
  template: `
    <section>Body</section>
  `,
  styles: [':host { display: block; }'],
})
export class CardComponent {}

@Component({ selector: 'app-long', templateUrl: './long.html', styleUrls: ['./long.css'] })
export class LongComponent {}

export const markup = `
  <section>
    <h2>Title</h2>
    <p>Body</p>
  </section>
`;
