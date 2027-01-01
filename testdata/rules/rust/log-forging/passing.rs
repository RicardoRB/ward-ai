use log::info;

fn run() {
    let user = std::env::args().nth(1).unwrap();
    let shown = user.escape_debug().to_string();
    info!("login by {}", shown);
    let count: u32 = std::env::args().nth(2).unwrap().parse().unwrap();
    info!("count {}", count);
    info!("started");
    let other = String::from("fixed");
    info!("value {}", other);
    println!("{}", user);
}

// Debug writes a line break as a backslash sequence, so nothing below writes a line of its own
fn written_with_debug() {
    let user = std::env::args().nth(1).unwrap();
    log::info!("login by {:?}", user);
    log::warn!("login by {user:?}");
    log::error!("login by {0:?}", user);
    log::debug!("login by {:#?}", user);
    log::trace!("login by {:>10?} {user:>10?} {user:02x?}", user);
    log::info!("login by {n:?}", n = user);
    log::info!("login by {0:?}", n = user);
    log::info!("{{{user:?}}}");
    info!("{:>2$?} {:?}", user, user.trim(), 8);
    info!("{:.*?}", 3, user);
    info!("{user:w$?}", w = 8);
    info!("{:?}", &user,);
    info!(r"login by \{user:?}");
    info!("\u{1F600} {user:?}");
    let note = std::env::var("NOTE").unwrap();
    info!("note {note:?} and {:?}", note);
}

fn fields_written_with_debug() {
    let user = std::env::args().nth(1).unwrap();
    tracing::info!(?user, "login");
    tracing::info!(who = ?user, "login");
    tracing::info!(session.who = ?user);
    tracing::info!("who" = ?user, "login");
    tracing::info!(target: "auth", ?user, "login by {:?}", user);
    tracing::info!(parent: &span, name: "login", who = ?user, "login by {user:?}");
    log::info!(user:?; "login");
    log::info!(user:?, count = 1; "login");
    log::info!(who:? = user; "login");
    log::info!(who:debug = user; "login by {}", "name");
    log::info!(target: "auth", user:?; "login by {user:?}");
    log::info!(target: "auth", "login by {:?}", user);
    log::info!(logger: log::logger(), who:? = user; "login");
}

fn a_text_made_with_debug() {
    let user = std::env::args().nth(1).unwrap();
    let inline = format!("by {user:?}");
    log::info!("{}", inline);
    let positional = format!("by {:?} {0:?}", user);
    log::info!("{positional}");
    let named = format!("by {n:?}", n = user);
    log::info!("{named}");
}

// info!("login by {}", user); is a comment
fn in_text_only() {
    let user = std::env::args().nth(1).unwrap();
    info!("write info!(\"{{}}\", user) to log {:?}", user);
}

#[derive(Debug)]
struct Login {
    who: String,
}

fn values_whose_debug_escapes(who: &Login, names: Vec<String>) {
    let user = std::env::args().nth(1).unwrap();
    let login = Login { who: user.clone() };
    log::info!("{login:?}");
    let listed = vec![user.clone()];
    log::info!("{listed:?}");
    let greeting = format!("hello {user}");
    log::info!("{greeting:?}");
    if let Ok(name) = std::env::var("NAME") {
        log::info!("{name:?}");
    }
    if let Some(first) = std::env::args().next() {
        log::info!("{first:?}");
    }
    let kept = lookup(&user).or_insert_with(|fresh| log::info!("{fresh:?}"));
    let mapped = lookup(&user).map(|value| log::info!("{value:?}"));
    log::info!("{:?}", Login { who: user });
}

// a name bound by Err(..) in another function says nothing here
fn another_function() {
    let e = std::env::args().nth(1).unwrap();
    log::info!("{e:?}");
}

async fn headers_hold_no_line_break(headers: HeaderMap) {
    for (name, value) in headers {
        let name = name.unwrap();
        debug!("skipped the header {}", &name);
    }
}

async fn typed_header(TypedHeader(agent): TypedHeader<UserAgent>) {
    info!("asked by {agent}");
}
