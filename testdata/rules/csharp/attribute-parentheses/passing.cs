using System;
[Serializable]
public class A
{
    [Obsolete("use N")]
    public void M() { }
    // [Obsolete()]
    private string text = "[Obsolete()]";
}
