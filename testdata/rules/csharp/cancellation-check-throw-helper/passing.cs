using System;
using System.Threading;

public class Work
{
    public void Run(CancellationToken token)
    {
        token.ThrowIfCancellationRequested();

        if (token.IsCancellationRequested)
        {
            Log();
            throw new OperationCanceledException();
        }

        if (token.IsCancellationRequested)
            return;
    }

    private void Log() { }

    // if (token.IsCancellationRequested) throw new OperationCanceledException();
    private string text = "if (token.IsCancellationRequested) throw new OperationCanceledException();";
}
