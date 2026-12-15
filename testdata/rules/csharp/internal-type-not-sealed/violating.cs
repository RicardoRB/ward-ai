namespace Shop;

internal class Basket
{
    public int Count { get; set; }
}

class Order
{
    private class Line
    {
        public int Quantity;
    }

    private sealed class Total
    {
    }
}

internal class Report : Basket
{
}
