using System.Threading.Tasks;

public class Library
{
    public async Task<int> Run()
    {
        var a = await Compute().ConfigureAwait(false);
        return await Compute().ConfigureAwait(true) + a;
    }

    private Task<int> Compute() => Task.FromResult(1);

    // var a = await Compute();
    private string text = "var a = await Compute();";
}
