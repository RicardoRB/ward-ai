using System.Text;
using Konscious.Security.Cryptography;

public class Hasher
{
    public byte[] Hash(string password, byte[] salt)
    {
        var argon = new Argon2id(Encoding.UTF8.GetBytes(password)) { Salt = salt, MemorySize = 4096, Iterations = 3, DegreeOfParallelism = 2 };
        return argon.GetBytes(32);
    }

    public byte[] Fast(string password, byte[] salt)
    {
        var argon = new Argon2id(Encoding.UTF8.GetBytes(password)) { Salt = salt, MemorySize = 65536, Iterations = 1 };
        return argon.GetBytes(32);
    }
}
