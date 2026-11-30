//! Starts the command-line application; imports no sibling modules.
#![deny(clippy::print_stderr, clippy::print_stdout)]

//! Entry point for the `neb` binary.

fn main() -> std::process::ExitCode {
    neb::main()
}
