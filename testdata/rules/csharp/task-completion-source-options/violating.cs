using System.Threading.Tasks;

public class Sources
{
    public void Make()
    {
        var a = new TaskCompletionSource<int>(TaskContinuationOptions.RunContinuationsAsynchronously);
        var b = new TaskCompletionSource(TaskContinuationOptions.None);
    }
}
