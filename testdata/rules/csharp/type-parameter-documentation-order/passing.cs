/// <summary>Holds.</summary>
/// <typeparam name="T">First.</typeparam>
/// <typeparam name="U">Second.</typeparam>
public class Holder<T, U>
{
    /// <summary>Only one.</summary>
    /// <typeparam name="U">Second.</typeparam>
    public void Part<V, U>() { }

    // <typeparam name="Zzz">Not documentation.</typeparam>
    public void Ordinary<W>() { }
    private string text = "/// <typeparam name=\"Zzz\">x</typeparam>";
}
