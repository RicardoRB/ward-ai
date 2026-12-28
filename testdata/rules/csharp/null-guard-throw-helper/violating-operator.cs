using System;

public class Named
{
    public override bool Equals(object other) => false;

    public override int GetHashCode() => 0;
}

public record Label(string Text);

public class Total
{
    public static Total operator +(Total left, Total right) => left;
}

public class Guards
{
    public void Run(Named named, Label label, Total total, Unknown unknown)
    {
        if (named == null)
            throw new ArgumentNullException(nameof(named));

        if (label == null)
            throw new ArgumentNullException(nameof(label));

        if (total == null)
            throw new ArgumentNullException(nameof(total));

        if (unknown == null)
            throw new ArgumentNullException(nameof(unknown));
    }
}
