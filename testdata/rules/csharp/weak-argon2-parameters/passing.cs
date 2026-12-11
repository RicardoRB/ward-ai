using System.Text;
using Konscious.Security.Cryptography;

public class Hasher
{
    public byte[] Hash(string password, byte[] salt)
    {
        var argon = new Argon2id(Encoding.UTF8.GetBytes(password)) { Salt = salt, MemorySize = 65536, Iterations = 3, DegreeOfParallelism = 2 };
        return argon.GetBytes(32);
    }

    public int Retries()
    {
        var loop = new Loop() { MemorySize = 10, Iterations = 1 };
        return loop.Iterations;
    }

    public string Describe()
    {
        // new Argon2id(key) { MemorySize = 4096 }
        return "new Argon2id(key) { MemorySize = 4096 }";
    }
}

public class Loop
{
    public int MemorySize { get; set; }
    public int Iterations { get; set; }
}
