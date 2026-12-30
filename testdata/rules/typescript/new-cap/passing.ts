
const a = new Widget();
const b = String(1);
const c = Number('2');
const d = Symbol('x');
const e = Date();
const f = widget();
const g = new _Private();
const h = $helper();
// const x = new widget();
const text = 'new widget(); Widget();';

// the platform, a package or another object chose these names
const i = new globalThing();
import { thing } from 'things';
const j = new thing();
const { emit } = require('events');
const k = new emit();
const { deep } = settings;
const l = new deep();
function open({ lazy }) { return new lazy(); }
import { Fragment } from 'view';
const m = Fragment({});
const { Portal } = require('view');
const n = Portal();
const { Other } = values;
const o = Other();
const p = Unknown();
function render(Tag) { return Tag(); }
const Slot = props.as;
const q = Slot();
const Memo = memo(() => null);
const r = Memo();
const Forwarded = forwardRef((props, ref) => null);
const s = Forwarded();

// nothing says what the project's module gives under these names
import { Box } from './box';
const t = Box();
const { Panel } = require('./panel');
const u = Panel();

// components: an element factory, `children`
const Heading = () => createElement('h1');
const v = Heading();
function Layout({ children }) { return children; }
const w = Layout({});
const Choice = (props) => props.on && React.createElement('b');
const y = Choice({});

// decorator factories
function Injectable() { return (target) => target; }
@Injectable()
class Service {}
const z = Injectable();

function Card(): JSX.Element { return null as any; }
const card = Card();
const Row: FC<Props> = () => null;
const row = Row({});
const Column = (props: PropsWithChildren<Props>) => props;
const column = Column({});
function Shell(props: { children?: string }) { return props; }
const shell = Shell({});
const Sealed = (): ClassDecorator => () => {};
const sealed = Sealed();

// components: a props type of this file holds `children`
interface PanelProps { children?: unknown }
function Panel(props: PanelProps) { return props.children; }
const panel = Panel(input);
function Frame(props: PanelProps) { return props; }
const frame = Frame(input);
type CardProps = { title: string; children?: unknown };
function Tile(props: CardProps) { return props.title; }
const tile = Tile(input);
interface DialogProps extends PanelProps { title: string }
function Dialog(props: DialogProps) { return props.title; }
const dialog = Dialog(input);
type DrawerProps = Theme & CardProps;
const Drawer = (props: DrawerProps) => props.title;
const drawer = Drawer(input);

// components: the body reads `children` of the first parameter
function Wrapper(props) { return props.children; }
const wrapper = Wrapper(input);
const Group = (props) => wrap(props?.children);
const group = Group(input);
const Section = props => props.children;
const section = Section(input);
function Aside(props) {
    const { children } = props;
    return children;
}
const aside = Aside(input);

// components: the first argument of an element factory is an element type
function Stack(props) { return props.items; }
const content = Stack(input);
const stack = jsx(Stack, { items: content });
const Banner = (props) => props.title;
const banner = React.createElement(Banner, null, Banner(input));

// `this` types the receiver, so the props are the parameter after it
function Ribbon(this: Window, props) { return props.children; }
const ribbon = Ribbon(input);
