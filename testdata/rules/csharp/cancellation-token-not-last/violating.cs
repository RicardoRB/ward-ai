using System.Threading;

public class Worker
{
    public void Run(CancellationToken token, int count) { }

    public void Middle(string name, CancellationToken token, int count) { }

    public void Pair(CancellationToken first, CancellationToken second, int count) { }

    public void Qualified(System.Threading.CancellationToken token, string name, out int result) { result = 0; }

    public void Local() { int Inner(CancellationToken token, string name) => 0; }

    public void Output(CancellationToken token, int count, out int result) { result = 0; }

    public void Maybe(CancellationToken? token, int count) { }
}
