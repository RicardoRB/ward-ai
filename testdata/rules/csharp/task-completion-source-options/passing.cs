using System.Threading.Tasks;

public class Sources
{
    public void Make()
    {
        var a = new TaskCompletionSource<int>(TaskCreationOptions.RunContinuationsAsynchronously);
        var b = new TaskCompletionSource();
    }

    // new TaskCompletionSource<int>(TaskContinuationOptions.None);
    private string text = "new TaskCompletionSource<int>(TaskContinuationOptions.None);";
}
