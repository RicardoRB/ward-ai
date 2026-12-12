public class Locks
{
    public void Run()
    {
        lock (typeof(Locks))
        {
        }

        lock ("shared")
        {
        }
    }
}
