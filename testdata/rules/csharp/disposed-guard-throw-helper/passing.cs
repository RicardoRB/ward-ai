using System;

public class Resource
{
    private bool disposed;
    private bool ready;

    public void Read()
    {
        ObjectDisposedException.ThrowIf(disposed, this);

        if (ready)
            throw new ObjectDisposedException(nameof(Resource));

        if (disposed)
            throw new InvalidOperationException("closed");
    }

    // if (disposed) throw new ObjectDisposedException(nameof(Resource));
    private string text = "if (disposed) throw new ObjectDisposedException(nameof(Resource));";
}
