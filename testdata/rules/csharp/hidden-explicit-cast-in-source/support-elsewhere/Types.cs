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
}
