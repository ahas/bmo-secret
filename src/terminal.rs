//! Reading a value at a terminal (docs/api.md, 「`ls`, `put` and `rm`」): the terminal is asked whether it is
//! one, and a line read there is read with nothing echoed, so the value never stands on the screen, in a
//! shell's history or in what the command prints afterwards.

use std::io::{self, BufRead, IsTerminal, Read, Write};

/// What standard input holds, as it came: one line asked of the terminal with nothing echoed where standard
/// input is the terminal, and the whole of it where it is not. The prompt is written to standard error, where a script
/// piping a value will not mistake it for the value.
pub fn line(prompt: &str) -> io::Result<String> {
  if !io::stdin().is_terminal() {
    let mut value = String::new();
    io::stdin().lock().read_to_string(&mut value)?;

    return Ok(value);
  }

  let echo = Echo::off()?;
  io::stderr().write_all(prompt.as_bytes())?;
  io::stderr().flush()?;

  let mut value = String::new();
  io::stdin().lock().read_line(&mut value)?;
  drop(echo);

  // The terminal echoes nothing while the value is typed, so the newline the return key sent is written
  // here, or the prompt and the next line of the terminal run together.
  io::stderr().write_all(b"\n")?;
  io::stderr().flush()?;

  Ok(value)
}

/// The terminal with its echo taken away, put back however this is left.
struct Echo {
  /// The settings to put back.
  held: libc::termios,
}

impl Echo {
  fn off() -> io::Result<Self> {
    // SAFETY: termios reads and writes only this process's own standard input.
    unsafe {
      let mut held = std::mem::zeroed::<libc::termios>();

      if libc::tcgetattr(libc::STDIN_FILENO, &mut held) != 0 {
        return Err(io::Error::last_os_error());
      }

      let mut quiet = held;
      quiet.c_lflag &= !libc::ECHO;

      if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &quiet) != 0 {
        return Err(io::Error::last_os_error());
      }

      Ok(Self { held })
    }
  }
}

impl Drop for Echo {
  fn drop(&mut self) {
    // SAFETY: the settings are this process's own terminal's, read a moment ago.
    unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &self.held) };
  }
}
