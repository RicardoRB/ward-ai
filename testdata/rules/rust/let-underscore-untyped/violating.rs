fn ignore(sender: &Sender, jobs: &Jobs) {
    let _ = sender.send(1);
    let _ = jobs.run(2);
    let _ = start();
}
