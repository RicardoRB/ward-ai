import { NgModule, Component } from '@angular/core';

@NgModule({ imports: [AModule, BModule, AModule], declarations: [CComponent] })
export class AppModule {}

@Component({ selector: 'a-c', template: '', imports: [X.forRoot(), Y, X.forRoot()] })
export class AComponent {}
