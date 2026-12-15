using System.Threading;

class Counter
{
    private readonly Lock modern = new();
    private readonly object monitorGate = new object();
    private readonly object published = new object();
    private readonly object unused = new object();
    private readonly object typed = new Guard();
    public readonly object exposed = new object();
    private int count;

    public void Add()
    {
        lock (modern) { count++; }
        Monitor.Enter(monitorGate);
        Monitor.Exit(monitorGate);
        lock (published) { }
        Use(published);
        lock (exposed) { }
        lock (typed) { }
    }

    private void Use(object value) { }
}

class Guard { }

partial class Split
{
    private readonly object gate = new object();

    public void Run()
    {
        lock (gate) { }
    }
}
