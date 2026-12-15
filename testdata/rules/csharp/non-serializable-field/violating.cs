using System;

namespace Shop
{
    public class Address
    {
        public string Street;
    }

    public struct Point
    {
        public int X;
    }

    [Serializable]
    public class Customer
    {
        private Address home;
        public Point Spot;
        private readonly Address work = new Address(), other = new Address();
        private string name;
    }
}
