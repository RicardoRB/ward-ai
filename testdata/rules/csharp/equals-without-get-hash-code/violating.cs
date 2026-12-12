public class Money
{
    public int Amount;

    public override bool Equals(object obj)
    {
        return obj is Money m && m.Amount == Amount;
    }
}
