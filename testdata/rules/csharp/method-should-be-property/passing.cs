using System.Collections;
using System.Threading.Tasks;

public class Account
{
    private int balance;

    public int[] GetHistory() => new int[0];
    public int GetBalance(int day) => balance;
    public void GetReady() { }
    public static int GetNext() => 1;
    public int Get() => balance;
    public int Getter() => balance;
    public int GetValue<T>() => balance;
    public Task GetLater() => Task.CompletedTask;
    public Task<int> GetCountLater() => Task.FromResult(1);
    public override int GetHashCode() => balance;
    public IEnumerator GetEnumerator() => null;
    internal int GetHidden() => balance;
    private int GetPrivate() => balance;
    public int GetTotal() => items.Sum();
    public Account GetCopy() => new Account();
    public int GetScaled() => balance * 2;
    public string GetName() { Log(); return owner; }
    private System.Collections.Generic.List<int> items;
    private string owner;
    private void Log() { }
}

internal class Hidden
{
    public int GetLevel() => 1;
}

public interface IReader
{
    int GetSize();
}

public class Reader : IReader
{
    public int GetSize() => 1;
}

public class Base2 { public virtual int GetWidth(int unit) => 1; }

public class Derived : Base2
{
    public override int GetWidth(int unit) => 2;
}
