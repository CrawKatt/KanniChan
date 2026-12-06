use std::path::Path;
use std::process::{Command, Stdio};

pub fn background_command(program: &Path) -> Command {
    let mut command = Command::new(program);

    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        command.creation_flags(CREATE_NO_WINDOW);
    }

    command
}

#[cfg(windows)]
pub fn give_way_to_games() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetPriorityClass(process: isize, priority_class: u32) -> i32;
    }

    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

    // SAFETY: GetCurrentProcess returns a pseudo-handle that is always valid for this process.
    unsafe {
        SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
    }
}

#[cfg(not(windows))]
pub fn give_way_to_games() {}
