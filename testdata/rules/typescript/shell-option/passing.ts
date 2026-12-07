import { spawn } from 'node:child_process';

export function run(file: string, args: string[]) {
  return spawn(file, args, {
    shell: false,
  });
}

// An object key that happens to be called shell is not a process option.
export const languageAliases = { js: 'javascript', sh: 'bash', shell: 'bash' };

export function highlight(language: string) {
  const settings = { shell: 'bash', theme: 'dark' };
  return render(language, settings);
}

export function listing(directory: string) {
  const options = { shell: true };
  console.log(options);
  return spawn('ls', [directory, languageAliases.shell]);
}
