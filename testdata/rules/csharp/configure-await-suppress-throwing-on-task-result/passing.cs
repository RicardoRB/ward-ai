using System.Threading.Tasks;

public class Worker
{
    public async Task Run(Task plain, Task<int> typed)
    {
        await plain.ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing);
        await typed.ConfigureAwait(false);
        await typed.ConfigureAwait(ConfigureAwaitOptions.ForceYielding);
        await ((Task)typed).ConfigureAwait(ConfigureAwaitOptions.SuppressThrowing);
    }
}
