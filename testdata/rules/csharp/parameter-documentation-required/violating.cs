public class A
{
    /// <summary>Adds.</summary>
    /// <param name="a">First.</param>
    public int Add(int a, int b) { return a + b; }

    /// <summary>Runs.</summary>
    public void Run(string name) { }

    /// <summary>Creates.</summary>
    public A(int size) { }

    /// <summary>Indexes.</summary>
    public int this[int index] => index;
}
/// <summary>Done.</summary>
public delegate void Done(int code);
