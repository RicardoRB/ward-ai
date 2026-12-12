using System.Threading.Tasks;

public class Library
{
    public async Task<int> Run()
    {
        var a = await Compute();
        return await Compute() + a;
    }

    private Task<int> Compute() => Task.FromResult(1);
}
