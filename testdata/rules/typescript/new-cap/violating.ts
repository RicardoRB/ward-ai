
const a = new widget();
const b = Widget(1);
const c = new thing(2);
function widget() {}
class Widget {}
const thing = makeThing();

// a helper that only builds data is not a component, so its capital letters say nothing
const OK = (value: number) => ({ value });
const ok = OK(1);
class Account {}
const account = Account();
function Total(amount: number) { return amount; }
const total = Total(2);
const Sum = function (amount: number) { return amount; };
const sum = Sum(3);
const Model = class {};
const model = Model();

import Parser from './parser';
const parser = Parser();
import { read as Reader } from 'reading';
const reader = Reader();
const Client = require('client');
const client = Client();
const { connect: Connect } = require('transport');
const link = Connect();

import * as space from 'space';
const s = new space();
import { lower } from './lower';
const l = new lower();
const { other } = require('../other');
const o = new other();
import { make as remake } from 'factory';
const r = new remake();
const build = (ctor) => new ctor();
for (const item of list) { new item(); }
const [first] = list;
const f = new first();

// props without `children`, its own or nested, are those of an ordinary function
interface CountProps { items: number; node: { children: string } }
function Count(props: CountProps) { return props.items; }
const count = Count(input);
type Depth = CountProps & { depth: number };
function Measure(props: Depth) { return props.depth; }
const measure = Measure(input);

// a second argument, and the argument of another function, are no element type
function Caption(text) { return text; }
const caption = Caption(input);
const built = jsx('div', Caption);
function Legend(text) { return text; }
const legend = Legend(input);
register(Legend);
