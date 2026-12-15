namespace Shop
{
    public class Use
    {
        public Derived Run(Castable item)
        {
            return (Derived)(Base)item;
        }
    }
}
