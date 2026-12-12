using System;
using System.Threading;

public class Work
{
    public void Run(CancellationToken token)
    {
        if (token.IsCancellationRequested)
            throw new OperationCanceledException();

        if (token.IsCancellationRequested)
        {
            throw new OperationCanceledException(token);
        }
    }
}
