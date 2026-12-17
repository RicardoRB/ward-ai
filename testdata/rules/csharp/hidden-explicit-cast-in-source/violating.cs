namespace Shop
{
    public class Base
    {
    }

    public class Derived : Base
    {
    }

    public class Castable
    {
        public static explicit operator Base(Castable value) => new Base();
    }

    public class Use
    {
        private readonly Castable stored = new Castable();

        public Derived Local()
        {
            var item = new Castable();
            var first = (Derived)item;
            return (Derived)stored;
        }

        public Derived Parameter(Castable item) => (Derived)item;
    }
}
