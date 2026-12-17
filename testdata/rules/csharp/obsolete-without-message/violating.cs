using System;

public class Legacy
{
    [Obsolete]
    public void Old() { }

    [ObsoleteAttribute]
    public void Older() { }
}
