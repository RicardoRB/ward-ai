public class Account
{
    private int balance;
    private string owner;

    public int GetBalance()
    {
        return balance;
    }

    protected string GetOwnerName() => owner;
}

public class Base
{
    public virtual int GetWidth() => 1;
}
