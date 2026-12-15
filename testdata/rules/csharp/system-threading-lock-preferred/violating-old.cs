class Counter
{
    private readonly object gate = new object();
    private static readonly object shared = new();
    private int count;

    public void Add()
    {
        lock (gate)
        {
            count++;
        }
    }

    public static void Touch()
    {
        lock (shared) { }
    }

    public void Both()
    {
        lock (gate) { lock (shared) { } }
    }
}
