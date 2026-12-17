using System;
using System.Security.Cryptography;
using System.Text;

public class Crypto
{
    public void Run(SymmetricAlgorithm algorithm, byte[] iv)
    {
        algorithm.Key = new byte[] { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 };
        algorithm.Key = Convert.FromBase64String("AAAAAaazaoensuthAAAAAaazaoensuth");
        algorithm.CreateEncryptor(Encoding.UTF8.GetBytes("0123456789abcdef"), iv);
        var gcm = new AesGcm(new byte[] { 1, 2, 3 });
    }
}
