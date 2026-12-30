using System;

public class Limits
{
    private long total;

    public void Run(double ratio)
    {
        if (ratio < 0)
            throw new ArgumentOutOfRangeException(nameof(ratio));

        if (total < 0)
            throw new ArgumentOutOfRangeException(nameof(total));
    }
}

public class Products
{
    public decimal Total(decimal unit, int quantity)
    {
        if (quantity < 0)
            throw new ArgumentOutOfRangeException(nameof(quantity));

        var area = unit * quantity;
        return area + Math.Abs(unit * quantity);
    }
}
