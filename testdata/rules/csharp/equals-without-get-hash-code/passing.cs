public class Money
{
    public int Amount;

    public override bool Equals(object obj)
    {
        return obj is Money m && m.Amount == Amount;
    }

    public override int GetHashCode()
    {
        return Amount;
    }
}

public class Other
{
    public bool Equals(Other other) { return true; }

    // public override bool Equals(object obj) { return true; }
    private string text = "public override bool Equals(object obj) { return true; }";
}
