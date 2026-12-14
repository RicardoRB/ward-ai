using System.Collections.Generic;
using System.Threading.Tasks;

public class Worker
{
    public async Task Run(Task first, Task second, Task[] many, List<Task> list)
    {
        await Task.WhenAll(first, second);
        await Task.WhenAll(many);
        await Task.WhenAll(list);
        Task.WaitAll(first, second);
        Task.WaitAll(many);
        await Task.WhenAny(first);
        await first;
    }
}
