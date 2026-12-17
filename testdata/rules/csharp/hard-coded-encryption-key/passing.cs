using System;
using System.Security.Cryptography;
using System.Text;

public class Crypto
{
    public void Run(SymmetricAlgorithm algorithm, byte[] iv, byte[] key, string name)
    {
        algorithm.Key = key;
        algorithm.Key = Convert.FromBase64String(name);
        algorithm.CreateEncryptor(key, iv);
        algorithm.CreateDecryptor(Encoding.UTF8.GetBytes(name), iv);
        var gcm = new AesGcm(key);
    }

    // algorithm.Key = new byte[] { 1, 2, 3 };
    private string text = "algorithm.Key = new byte[] { 1, 2, 3 };";
}
