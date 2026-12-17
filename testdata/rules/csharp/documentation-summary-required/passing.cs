public class A
{
    /// <summary>Has one.</summary>
    public int Fine;

    /// <inheritdoc/>
    public override string ToString() => "";

    /// <include file="a.xml" path="doc/members/member"/>
    public int Included;

    // <remarks>Not documentation.</remarks>
    public int Ordinary;
    private string text = "/// <remarks>text</remarks>";
}
