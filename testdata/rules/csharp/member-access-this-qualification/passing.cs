using System;

class Account
{
    private int balance;
    private string owner = "";
    private readonly Func<int> source;

    public Account(int balance, string owner, Func<int> source)
    {
        this.balance = balance;
        this.owner = owner;
        this.source = source;
    }

    public void Deposit(int amount)
    {
        balance += amount;
        Notify(this);
        var other = this;
    }

    public int Shadow(int balance)
    {
        return this.balance + balance;
    }

    public int Later()
    {
        var total = this.balance;
        int balance = 3;
        return total + balance;
    }

    public int InLambda()
    {
        Func<string, int> add = owner => owner.Length + this.owner.Length;
        return add("x");
    }

    public int Mixed()
    {
        this.balance++;
        return balance;
    }

    public int Extended() => this.Doubled();

    public Action Handler() => this.Notify;

    private static void Notify(Account account) { }

    private void Notify() { }
}

static class Extensions
{
    public static int Doubled(this Account account) => 2;
}

class Counter(int step)
{
    private int step = 1;

    public int Next() => this.step + 1;
}
