using System;

public enum Level { Low, High }

public struct Money
{
    public static bool operator <(Money left, int right) => true;

    public static bool operator >(Money left, int right) => false;
}

public class Other
{
    public void Run(Level level, int? count, Money price, Missing.Amount amount)
    {
        if (level == 0)
            throw new ArgumentOutOfRangeException(nameof(level));

        if (count < 0)
            throw new ArgumentOutOfRangeException(nameof(count));

        if (price < 0)
            throw new ArgumentOutOfRangeException(nameof(price));

        if (amount.Value <= 0)
            throw new ArgumentOutOfRangeException(nameof(amount));
    }
}
