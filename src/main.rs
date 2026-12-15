#![forbid(unsafe_code)]
//! SigmaOS-accessibility-applications CLI.
//!
//!   a11y-apps list              Show a11y settings + detected AT tools
//!   a11y-apps get KEY           Show one setting (on|off)
//!   a11y-apps set KEY on|off    Toggle a setting
//!   a11y-apps tools             List detected AT binaries
//!
//! Env: SIGMAOS_GSETTINGS, SIGMAOS_WHICH_DIRS.

use std::process::ExitCode;

use accessibility_applications::{
    detect_tools, get_enabled, list_settings, set_enabled, BOOL_KEYS,
};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-accessibility-applications: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-accessibility-applications <command>\n\
         \n\
         commands:\n\
         \x20 list\n\
         \x20 get KEY\n\
         \x20 set KEY on|off\n\
         \x20 tools";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        help();
    }
    match args[0].as_str() {
        "list" => {
            match list_settings() {
                Ok(settings) => {
                    if settings.is_empty() {
                        println!("a11y schema not available");
                    }
                    for (k, v) in settings {
                        println!("{}\t{}", k, if v { "on" } else { "off" });
                    }
                }
                Err(e) => return fail(e),
            }
            for (t, found) in detect_tools() {
                println!(
                    "tool\t{}\t{}\t{}",
                    t.id,
                    if found { "installed" } else { "missing" },
                    t.description
                );
            }
            ExitCode::SUCCESS
        }
        "get" => {
            let Some(key) = args.get(1) else { usage() };
            match get_enabled(key) {
                Ok(v) => {
                    println!("{}", if v { "on" } else { "off" });
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "set" => {
            if args.len() < 3 {
                usage();
            }
            let enabled = match args[2].as_str() {
                "on" | "true" | "1" | "yes" => true,
                "off" | "false" | "0" | "no" => false,
                other => return fail(format_args!("want on|off, got '{other}'")),
            };
            match set_enabled(&args[1], enabled) {
                Ok(()) => {
                    println!("{} = {}", args[1], if enabled { "on" } else { "off" });
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        "tools" => {
            for (t, found) in detect_tools() {
                println!(
                    "{}\t{}\t{}",
                    t.binary,
                    if found { "installed" } else { "missing" },
                    t.description
                );
            }
            ExitCode::SUCCESS
        }
        "keys" => {
            for (k, desc) in BOOL_KEYS {
                println!("{}\t{}", k, desc);
            }
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}
