using System;
using System.Threading.Tasks;

public class Worker
{
    public async Task RunAsync()
    {
        Console.WriteLine("work");
    }

    public async Task<int> CountAsync() => 3;

    public async Task OuterAsync()
    {
        async Task Inner()
        {
            Console.WriteLine("inner");
        }
        await Inner();
    }

    public void Start()
    {
        Func<Task> run = async () => { Console.WriteLine("x"); };
    }
}
