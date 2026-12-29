
function Header() { return <h1 />; }
const a = Header();
const Item = (props) => props.on && <li />;
const b = Item({});
const Choice = (props) => (props.on ? <a /> : null);
const c = Choice({});
function Guarded(props) {
    if (!props.on) {
        return null;
    }
    return <p />;
}
const d = Guarded({});
function Footer() { return null; }
const e = <Footer />;
const f = Footer();
import Nav from './nav';
const g = <Nav />;
const h = Nav();
