using System;
using System.Threading.Tasks;

public class Jobs
{
    public void Start(Task task)
    {
        Task.Factory.StartNew(() => 1);
        var next = task.ContinueWith(t => 2);
    }
}
