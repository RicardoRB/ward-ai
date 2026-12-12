using System;

public class Legacy
{
    [Obsolete("use New instead")]
    public void Old() { }

    [Obsolete("use New instead", true)]
    public void Older() { }

    // [Obsolete]
    private string text = "[Obsolete]";
}
