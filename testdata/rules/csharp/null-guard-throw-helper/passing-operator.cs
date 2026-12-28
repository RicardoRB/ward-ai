using System;

public class Amount
{
    public static bool operator ==(Amount left, Amount right) => true;

    public static bool operator !=(Amount left, Amount right) => false;
}

public class Price : Amount { }

public struct Weight
{
    public static bool operator ==(Weight left, object right) => true;

    public static bool operator !=(Weight left, object right) => false;
}

public partial class Volume { }

public partial class Volume
{
    public static bool operator ==(Volume left, Volume right) => true;

    public static bool operator !=(Volume left, Volume right) => false;
}

public class Guards
{
    private readonly Price total;

    public void Run(Amount amount, Price price, Weight weight, Volume volume)
    {
        if (amount == null)
            throw new ArgumentNullException(nameof(amount));

        if (price == null)
        {
            throw new ArgumentNullException(nameof(price));
        }

        if (weight == null)
            throw new ArgumentNullException(nameof(weight));

        if (volume == null)
            throw new ArgumentNullException(nameof(volume));

        var copy = price;
        if (copy == null)
            throw new ArgumentNullException(nameof(copy));

        if (total == null)
            throw new ArgumentNullException(nameof(total));
    }
}
