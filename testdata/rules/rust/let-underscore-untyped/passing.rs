fn ignore(sender: &Sender, jobs: &Jobs, value: u32) {
    let _: Result<(), SendError> = sender.send(1);
    let _guard = jobs.run(2);
    let _ = value;
    let _ = 5;
    let text = "let _ = sender.send(1);";
    // let _ = sender.send(1);
    let _ = text;
}
