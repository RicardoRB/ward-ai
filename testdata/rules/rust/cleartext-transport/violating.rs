fn mailer() {
    let plain = SmtpTransport::builder_dangerous("mail.example.org").build();
    let other = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("mail.example.org").build();
}
