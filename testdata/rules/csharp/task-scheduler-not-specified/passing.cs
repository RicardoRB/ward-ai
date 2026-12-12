using System;
using System.Threading;
using System.Threading.Tasks;

public class Jobs
{
    public void Start(Task task)
    {
        Task.Factory.StartNew(() => 1, CancellationToken.None, TaskCreationOptions.None, TaskScheduler.Default);
        var next = task.ContinueWith(t => 2, TaskScheduler.Default);
        Task.Run(() => 3);
    }

    // Task.Factory.StartNew(() => 1);
    private string text = "Task.Factory.StartNew(() => 1);";
}
