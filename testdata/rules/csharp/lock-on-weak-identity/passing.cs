public class Locks
{
    private readonly object gate = new object();

    public void Run()
    {
        lock (gate)
        {
        }
    }

    // lock (typeof(Locks)) { }
    private string text = "lock (typeof(Locks)) { }";
}
