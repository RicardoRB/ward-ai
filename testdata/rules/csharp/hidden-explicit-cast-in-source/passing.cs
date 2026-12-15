namespace Shop
{
    public class Base
    {
    }

    public class Mid : Base
    {
    }

    public class Derived : Mid
    {
    }

    public class Castable
    {
        public static explicit operator Base(Castable value) => new Base();
    }

    public class Direct
    {
        public static explicit operator Derived(Direct value) => new Derived();
    }

    public class Both
    {
        public static explicit operator Base(Both value) => new Base();
        public static explicit operator Derived(Both value) => new Derived();
    }

    public class Ambiguous
    {
        public static explicit operator Base(Ambiguous value) => new Base();
        public static explicit operator Mid(Ambiguous value) => new Mid();
    }

    public class Sideways
    {
        public static explicit operator Other(Sideways value) => new Other();
    }

    public class Other
    {
    }

    public class Use
    {
        public void Cases(Castable castable, Direct direct, Both both, Base plain, object any, Ambiguous ambiguous, Sideways sideways)
        {
            var written = (Derived)(Base)castable;
            var exact = (Base)castable;
            var one = (Derived)direct;
            var two = (Derived)both;
            var down = (Derived)plain;
            var unknown = (Derived)any;
            var many = (Derived)ambiguous;
            var unrelated = (Derived)sideways;
            var untyped = (Derived)Undeclared();
        }
    }
}
