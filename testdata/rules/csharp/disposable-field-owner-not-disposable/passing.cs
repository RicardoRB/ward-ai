using System;
using System.IO;
using System.Threading.Tasks;

public class Disposing : IDisposable
{
    private readonly FileStream stream = new FileStream("a.log", FileMode.Create);

    public void Dispose() => stream.Dispose();
}

public class Borrowing
{
    private readonly Stream stream;

    public Borrowing(Stream stream)
    {
        this.stream = stream;
    }
}

public class Plain
{
    private readonly object gate = new object();
    private readonly string name = new string('a', 2);
}

public class Sharing
{
    private static readonly FileStream Shared = new FileStream("c.log", FileMode.Create);
}

public class Waiting
{
    private Task work = new Task(() => { });
}

public class Derived : Disposing
{
    private MemoryStream buffer = new MemoryStream();
}

public struct Holder
{
    public int Value;
}
