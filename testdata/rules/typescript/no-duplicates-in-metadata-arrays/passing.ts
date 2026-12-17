import { NgModule } from '@angular/core';

@NgModule({ imports: [AModule, BModule], declarations: [CComponent, DComponent] })
export class AppModule {}

@NgModule({ imports: [X.forRoot(1), X.forRoot(2)], bootstrap: [] })
export class OtherModule {}

const other = { imports: [A, A] };
const text = '@NgModule({ imports: [A, A] })';
// @NgModule({ imports: [A, A] })
