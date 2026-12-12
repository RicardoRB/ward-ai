using System;

public class MarkerAttribute : Attribute
{
}

public class NamedAttribute : Attribute, IDisposable
{
    public void Dispose() { }
}
