using System.Threading.Tasks;

public class Worker
{
    public async Task Run(Task<int> typed)
    {
        await typed.ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing);
        await typed.ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing | ConfigureAwaitOptions.ForceYielding);
    }
}
