using System;

class Account
{
    private int balance;
    private string owner = "";
    public int Limit { get; set; }
    public event EventHandler Changed;

    public void Deposit(int amount)
    {
        this.balance += amount;
        this.Notify();
    }

    public string Describe() => this.owner + this.Limit;

    public int Remaining
    {
        get { return this.Limit - this.balance; }
    }

    private void Notify()
    {
        this.balance = 0;
    }
}
