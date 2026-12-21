using System;

namespace Shop.Orders;

public interface IShipper
{
    void Ship(int a, int b, int c, int d, int e, int f, int g);
}

public class Order : Base, IPlanner
{
    public Order(int a, int b, int c, int d, int e, int f, int g)
    {
    }

    // An override repeats the signature of its base member.
    public override void Run(int a, int b, int c, int d, int e, int f, int g, int h) { }

    // An explicit interface implementation repeats the signature of the interface member.
    void IPlanner.Plan(int a, int b, int c, int d, int e, int f, int g, int h)
    {
    }

    // Seven parameters are within the limit.
    public void Place(string customer, string street, string city, string zip, string country, int quantity, decimal price)
    {
    }

    public int Local()
    {
        // Parameters of a local function and a lambda belong to them, not to the method.
        int Add(int a, int b, int c, int d, int e, int f, int g, int h) => a + b + c + d + e + f + g + h;
        Func<int, int, int, int, int, int, int, int, int> sum = (a, b, c, d, e, f, g, h) => a + b + c + d + e + f + g + h;
        return Add(1, 2, 3, 4, 5, 6, 7, 8) + sum(1, 2, 3, 4, 5, 6, 7, 8);
    }

    // A delegate type, an indexer and an operator are not methods or constructors.
    public delegate void Notify(int a, int b, int c, int d, int e, int f, int g, int h);

    public int this[int a, int b, int c, int d, int e, int f, int g, int h] => a;

    public string Text => "void Place(int a, int b, int c, int d, int e, int f, int g, int h)";
}

public record Point(int A, int B, int C, int D, int E, int F, int G, int H);
