using System.Threading.Tasks;
public class A
{
    /// <summary>Runs.</summary>
    public void Run() { }

    /// <summary>Counts.</summary>
    /// <returns>The count.</returns>
    public int Count() { return 1; }

    /// <summary>Waits.</summary>
    /// <returns>A task.</returns>
    public Task Wait() { return Task.CompletedTask; }

    // <returns>Nothing.</returns>
    public void Ordinary() { }
    private string text = "/// <returns>Nothing.</returns> public void Fake() { }";
}
