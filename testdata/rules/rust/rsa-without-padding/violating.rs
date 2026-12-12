fn encrypt(rsa: &Rsa<Public>, data: &[u8], out: &mut [u8]) {
    let _ = rsa.public_encrypt(data, out, Padding::NONE);
}
