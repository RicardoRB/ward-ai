public class A
{
    /// <summary>Runs.</summary>
    /// <param name="a">Named.</param>
    public void Run(int a) { }

    /// <summary>Walks.</summary>
    /// <typeparam name="T">Not a param element.</typeparam>
    public void Walk<T>() { }

    // <param>Not documentation.</param>
    public void Ordinary(int a) { }
    private string text = "/// <param>x</param>";
}
