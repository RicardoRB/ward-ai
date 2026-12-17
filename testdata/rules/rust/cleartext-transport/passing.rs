fn mailer() {
    let secure = SmtpTransport::relay("mail.example.org").unwrap().build();
    let start = SmtpTransport::starttls_relay("mail.example.org").unwrap().build();
}

// SmtpTransport::builder_dangerous("host") in a comment
const NOTE: &str = "SmtpTransport::builder_dangerous(\"host\")";
