public class Money
{
    public int Amount;

    public static bool operator ==(Money a, Money b) { return a.Amount == b.Amount; }

    public static bool operator !=(Money a, Money b) { return !(a == b); }
}
