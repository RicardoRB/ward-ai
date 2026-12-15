using System.Threading.Tasks;

public class Racer
{
    public async Task Race(Task work)
    {
        await Task.WhenAny(work, Task.Delay(1000));
    }

    public async Task RaceLocal(Task work, int milliseconds)
    {
        var timeout = Task.Delay(milliseconds);
        await Task.WhenAny(work, timeout);
    }
}
