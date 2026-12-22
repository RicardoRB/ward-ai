using System.Threading;

public class Worker
{
    public void Run(int count, CancellationToken token) { }

    public void Single(CancellationToken token) { }

    public void Out(CancellationToken token, out int result) { result = 0; }

    public void Save(Request r, CancellationToken waiting, CancellationToken cancellationToken) { }

    public void Extra(string r, CancellationToken t, CancellationToken? extra) { }

    public void Nullable(string r, System.Threading.CancellationToken? token) { }

    public void Optional(CancellationToken token, int retries = 3) { }

    public void Output(int count, CancellationToken token, out int result) { result = 0; }

    public void Reference(CancellationToken token, ref int total) { }

    public void Spread(CancellationToken token, params string[] names) { }

    public void Qualified(string name, System.Threading.CancellationToken token) { }

    // public void Run(CancellationToken token, int count) { }
    private string text = "public void Run(CancellationToken token, int count) { }";
}
