public class Money
{
    public int Amount;

    public static bool operator ==(Money a, Money b) { return a.Amount == b.Amount; }

    public static bool operator !=(Money a, Money b) { return !(a == b); }

    public override bool Equals(object obj) { return obj is Money m && this == m; }

    public override int GetHashCode() { return Amount; }
}

public class Plain
{
    public static Plain operator +(Plain a, Plain b) { return a; }

    // public static bool operator ==(Plain a, Plain b) { return true; }
    private string text = "public static bool operator ==(Plain a, Plain b) { return true; }";
}
