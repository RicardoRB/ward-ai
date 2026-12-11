public class A
{
    /// <summary>Documents the method.</summary>
    public void Run()
    {
        // an ordinary comment
        var a = 1;
        /// <summary>A local function can be documented.</summary>
        void Local() { }
        Local();
        var text = "/// not a comment";
    }

    /// <summary>Documents the field.</summary>
    public int Field;
}
