using System;
using System.Security.Cryptography;
using System.Text;

public class Encryption
{
    private static readonly byte[] FixedIv = { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 };

    public byte[] Zeros(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        var iv = new byte[16];
        using var encryptor = aes.CreateEncryptor(key, iv);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Listed(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        var iv = new byte[] { 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10 };
        using var encryptor = aes.CreateEncryptor(key, iv);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] FromText(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        using var encryptor = aes.CreateEncryptor(key, Encoding.UTF8.GetBytes("0123456789abcdef"));
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] FromField(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        using var encryptor = aes.CreateEncryptor(key, FixedIv);
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }

    public byte[] Assigned(byte[] key, byte[] data)
    {
        using var aes = Aes.Create();
        aes.Key = key;
        aes.IV = Convert.FromBase64String("AAECAwQFBgcICQoLDA0ODw==");
        using var encryptor = aes.CreateEncryptor();
        return encryptor.TransformFinalBlock(data, 0, data.Length);
    }
}
