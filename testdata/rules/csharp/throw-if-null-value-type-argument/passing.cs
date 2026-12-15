using System;

public class Account
{
    public void Deposit(string name, object payload, int[] counts, Account other)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(payload);
        ArgumentNullException.ThrowIfNull(counts);
        ArgumentNullException.ThrowIfNull(other, nameof(other));
        ArgumentNullException.ThrowIfNullOrEmpty(name);
        Guard.ThrowIfNull(3);
    }
}

public static class Guard
{
    public static void ThrowIfNull(int value) { }
}
