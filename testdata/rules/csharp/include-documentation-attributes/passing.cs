public class A
{
    /// <include file="a.xml" path="doc/members/member"/>
    public int Fine;

    /// <summary>No include element.</summary>
    public int Plain;

    // <include file="a.xml"/>
    public int Ordinary;
    private string text = "/// <include file=\"a.xml\"/>";
}
