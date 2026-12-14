public class Counter : IDisposable
{
    private int total;
    private readonly string name = "n";

    public int Add(int x)
    {
        total += x;
        return total;
    }

    public string Label()
    {
        return this.name;
    }

    public string Show()
    {
        return name + "!";
    }

    public void Dispose()
    {
        System.Console.WriteLine("done");
    }

    public virtual int Hook(int x)
    {
        return x;
    }

    public static int Pure(int x)
    {
        return x;
    }

    public void Empty()
    {
    }

    public void NotYet()
    {
        throw new System.NotImplementedException();
    }

    private void OnClick(object sender, System.EventArgs e)
    {
        System.Console.WriteLine("click");
    }

    [System.Obsolete]
    private int Old(int x)
    {
        return x;
    }

    private int Chain(int x)
    {
        return Add(x);
    }
}

public partial class Split
{
    private int Quiet(int x)
    {
        return x;
    }
}

public class Child : Vendor.Base
{
    private int Guess(int x)
    {
        return x;
    }
}

public abstract class Base
{
    public abstract int Run();

    protected override string ToString()
    {
        return "b";
    }
}
