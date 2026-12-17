def run(command):
    execute(command, shell=True)
    self.runner.start(command, check=True, shell=True)
