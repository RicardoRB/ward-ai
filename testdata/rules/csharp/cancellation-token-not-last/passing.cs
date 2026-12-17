using System.Threading;

public class Worker
{
    public void Run(int count, CancellationToken token) { }

    public void Single(CancellationToken token) { }

    public void Out(CancellationToken token, out int result) { result = 0; }

    // public void Run(CancellationToken token, int count) { }
    private string text = "public void Run(CancellationToken token, int count) { }";
}
