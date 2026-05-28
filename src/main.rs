use std::process::ExitCode;

mod lang;

fn main() -> ExitCode {
    let mut args = std::env::args();
    let _program_name = args.next().unwrap();

    let Some(path) = args.next() else {
        eprintln!("purpur: expected file path");
        return ExitCode::FAILURE;
    };

    let src = match std::fs::read_to_string(&path) {
        Ok(src) => src,
        Err(err) => {
            eprintln!("purpur: couldn't read file {err:?}");
            return ExitCode::FAILURE;
        }
    };

    let mut parser = lang::parser::Parser::new(&src);
    let defs = match parser.parse() {
        Ok(defs) => defs,
        Err(err) => {
            lang::parser::print_parse_error(std::path::Path::new(&path), &src, err);
            return ExitCode::FAILURE;
        }
    };

    println!("{:?}", defs);

    ExitCode::SUCCESS
}
