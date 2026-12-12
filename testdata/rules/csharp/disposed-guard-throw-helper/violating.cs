using System;

public class Resource
{
    private bool disposed;
    private bool _disposed;

    public void Read()
    {
        if (disposed)
            throw new ObjectDisposedException(nameof(Resource));
    }

    public void Write()
    {
        if (this._disposed)
        {
            throw new ObjectDisposedException(GetType().Name);
        }
    }
}
