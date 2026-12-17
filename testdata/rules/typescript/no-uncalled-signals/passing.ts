import { Component, computed, signal } from '@angular/core';

@Component({ selector: 'app-count', template: '' })
export class CountComponent {
  count = signal(0);
  double = computed(() => this.count() * 2);
  label = 'count';
  open = false;

  show(): string {
    if (this.count()) {
      return 'has';
    }
    const none = !this.double();
    const pass = this.label ? this.count : this.double;
    return this.open && this.count() ? 'yes' : none ? 'no' : String(pass);
  }
}

// if (this.count) {}
export const text = 'if (this.count) {}';
