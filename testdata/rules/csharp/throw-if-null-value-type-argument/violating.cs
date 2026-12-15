using System;

public struct Amount { public int Cents; }

public class Account
{
    public void Deposit(int count, Amount amount, double? rate, string name)
    {
        ArgumentNullException.ThrowIfNull(count);
        ArgumentNullException.ThrowIfNull(amount, "amount");
        ArgumentNullException.ThrowIfNull(rate);
        ArgumentNullException.ThrowIfNull(name);
    }
}
