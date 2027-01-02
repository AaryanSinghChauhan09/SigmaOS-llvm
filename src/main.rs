#![forbid(unsafe_code)]

//! SigmaOS-llvm — udev/sysctl-style rule file tool.
//!
//! Commands:
//!   check <file>              Validate a rule file
//!   render <file>             Normalize and print rules
//!   add <file> <key> <op> <value>
//!                           Append a one-token rule line (match ops
//!                           like == become matches, = becomes an action)
//!   list <dir>                Check every *.rules/*.conf file in a dir
//!
//! Rule format: one rule per line, comma-separated `KEY OP VALUE`
//! tokens; `#` comments and blank lines are ignored.

use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_llvm::RuleFile;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("llvm: {msg}");
    ExitCode::FAILURE
}

fn usage() -> ! {
    eprintln!(
        "usage: sigmaos-llvm <command> [args]\n\
         commands:\n\
         \x20 check <file>\n\
         \x20 render <file>\n\
         \x20 add <file> <key> <op> <value>\n\
         \x20 list <dir>"
    );
    std::process::exit(2);
}

fn read_rules(path: &std::path::Path) -> Result<RuleFile, ExitCode> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return Err(fail(format!("cannot read {}: {e}", path.display()))),
    };
    match RuleFile::parse(&text) {
        Ok(f) => Ok(f),
        Err(e) => Err(fail(format!("{}: {e}", path.display()))),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    match args[0].as_str() {
        "check" => {
            if args.len() != 2 {
                usage();
            }
            match read_rules(&PathBuf::from(&args[1])) {
                Ok(f) => {
                    println!("{}: {} rule(s) OK", args[1], f.len());
                    ExitCode::SUCCESS
                }
                Err(c) => c,
            }
        }
        "render" => {
            if args.len() != 2 {
                usage();
            }
            match read_rules(&PathBuf::from(&args[1])) {
                Ok(f) => {
                    print!("{}", f.render());
                    ExitCode::SUCCESS
                }
                Err(c) => c,
            }
        }
        "add" => {
            if args.len() != 5 {
                usage();
            }
            let path = PathBuf::from(&args[1]);
            // Validate by round-tripping a candidate line through parse.
            let candidate = format!("{} {} {}\n", args[2], args[3], args[4]);
            if let Err(e) = RuleFile::parse(&candidate) {
                return fail(format!("invalid rule: {e}"));
            }
            use std::io::Write;
            match std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                Ok(mut f) => match writeln!(f, "{}", candidate.trim_end()) {
                    Ok(()) => {
                        println!("added rule to {}", path.display());
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(format!("cannot write {}: {e}", path.display())),
                },
                Err(e) => fail(format!("cannot open {}: {e}", path.display())),
            }
        }
        "list" => {
            if args.len() != 2 {
                usage();
            }
            let dir = PathBuf::from(&args[1]);
            let entries = match std::fs::read_dir(&dir) {
                Ok(e) => e,
                Err(e) => return fail(format!("cannot read {}: {e}", dir.display())),
            };
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "rules" || x == "conf"))
                .collect();
            files.sort();
            let mut bad = false;
            for f in files {
                match read_rules(&f) {
                    Ok(rf) => println!("{}: {} rule(s) OK", f.display(), rf.len()),
                    Err(c) => {
                        bad = true;
                        let _ = c;
                    }
                }
            }
            if bad {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        _ => usage(),
    }
}
