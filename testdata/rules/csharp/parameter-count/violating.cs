using System;

namespace Shop.Orders;

public interface IOrderFactory
{
    Order Create(int a, int b, int c, int d, int e, int f, int g, int h);
}

public class Order
{
    public Order(int a, int b, int c, int d, int e, int f, int g, int h)
    {
    }

    public void Place(string customer, string street, string city, string zip, string country, int quantity, decimal price, bool express)
    {
    }

    public static decimal Price(
        decimal net,
        decimal tax,
        decimal discount,
        decimal shipping,
        decimal handling,
        decimal insurance,
        decimal fee,
        decimal rounding)
    {
        return net;
    }

    public T Convert<T>(object a, object b, object c, object d, object e, object f, object g, params object[] rest)
    {
        return default;
    }

    public class Nested
    {
        public void Deep(int a, int b, int c, int d, int e, int f, int g, int h) { }
    }
}
