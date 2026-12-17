public class A
{
    /// <summary>Runs.</summary>
    /// <param name="a">Has text.</param>
    public void Run(int a) { }

    /// <summary>Links.</summary>
    /// <param name="a"><see cref="A"/></param>
    public void Link(int a) { }

    // <param name="a"></param>
    public void Ordinary(int a) { }
    private string text = "/// <param name=\"a\"></param>";
}
