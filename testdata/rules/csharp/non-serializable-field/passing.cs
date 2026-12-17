using System;
using System.Collections.Generic;

namespace Shop
{
    [Serializable]
    public class Marked
    {
        public string Street;
    }

    public class Plain
    {
    }

    public abstract class Shape
    {
    }

    public interface IThing
    {
    }

    public enum Color { Red }

    public class Derived : Exception
    {
    }

    [Serializable]
    public class Customer
    {
        private Marked home;
        [NonSerialized]
        private Plain cache;
        private static Plain shared;
        private Shape shape;
        private IThing thing;
        private Color color;
        private Derived error;
        private Plain[] many;
        private List<Plain> list;
        private Plain Property { get; set; }
        private const int Limit = 3;
    }

    public class NotSerialized
    {
        private Plain plain;
    }
}
