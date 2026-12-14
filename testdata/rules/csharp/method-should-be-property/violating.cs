public class Account
{
    private int balance;
    private string owner;
    private Account parent;

    public int GetBalance()
    {
        return balance;
    }

    protected string GetOwnerName() => owner;

    public int GetParentBalance() => this.parent.balance;
}

public class Base
{
    private int width;
    public virtual int GetWidth() => width;
}
