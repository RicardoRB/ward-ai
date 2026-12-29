fn run() {
    let user = std::env::args().nth(1).unwrap();
    log::info!("login by {}", user);
    let note = std::env::var("NOTE").unwrap();
    tracing::warn!("note {note}");
    let who = std::env::args().nth(2).unwrap();
    tracing::error!(user = %who, "failed");
}

fn written_with_display() {
    let user = std::env::args().nth(1).unwrap();
    info!("{}", user);
    info!("{user}");
    info!("{0}", user);
    info!("{n}", n = user);
    info!("{:>10}", user);
    info!("{:?} then {}", user, user);
    info!("{0:?} {0}", user);
    info!("{user:?} {user}");
    info!("{n:?} {}", n = user);
    info!("{:?} {}", "fixed", user);
    info!("{} {:?}", user, "fixed");
    info!("{:>2$} {:?}", user, "fixed", 8);
    info!("{:.*} {:?}", 3, user, "fixed");
    info!("{:?} {:w$}", "fixed", user, w = 8);
    info!("{{:?}} {}", user);
    info!("{{user:?}} {user}");
    info!("\u{7b}:?}} {}", user);
    info!(target: "x", "{} {:?}", user, "fixed");
    info!("{}", user.trim());
    info!("{}", format!("<{user}>"));
}

fn fields_written_with_display() {
    let user = std::env::args().nth(1).unwrap();
    tracing::info!(%user, "login");
    tracing::info!(who = %user, "login");
    tracing::info!(who = user, "login");
    tracing::info!(?user, "login by {}", user);
    log::info!(user:%; "login");
    log::info!(who = user; "login");
    log::info!(who:display = user; "login");
    log::info!(user:?; "login by {user}");
    log::info!(target: "auth", "login by {}", user);
}

fn texts_made_with_display() {
    let user = std::env::args().nth(1).unwrap();
    let both = format!("{user:?} {user}");
    info!("{both}");
    let plain = format!("{:?} {}", "fixed", user);
    info!("{plain}");
    let joined = format!("{:?}", "fixed") + &user;
    info!("{joined}");
    let echoed = format!("{:?}", echo(user.clone()));
}

fn echo(text: String) -> String {
    info!("{text}");
    text
}
