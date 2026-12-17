public class A
{
    /// <summary>Adds.</summary>
    /// <param name="a">The first number.</param>
    /// <param name="b">The second number.</param>
    public int Add(int a, int b) { return a + b; }

    /// <summary>Empty texts are not compared.</summary>
    /// <param name="a"></param>
    /// <param name="b"></param>
    public int Empty(int a, int b) { return a + b; }

    // <param name="a">Same.</param>
    // <param name="b">Same.</param>
    public int Ordinary(int a, int b) { return a + b; }
    private string text = "/// <param name=\"a\">Same.</param>";
}

public class ReferenceWards
{
    /// <summary>Loads.</summary>
    /// <param name="first">The <see cref="System.Reflection.Assembly"/> to read.</param>
    /// <param name="second">The <see cref="System.Type"/> to read.</param>
    public void Load(object first, object second) { }
}
