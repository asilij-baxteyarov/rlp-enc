mod rlp;

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(input) = args.next() else {
        print_usage();
        return ExitCode::from(2);
    };

    if input == "--help" || input == "-h" {
        print_usage();
        return ExitCode::SUCCESS;
    }

    if args.next().is_some() {
        eprintln!("error: pass a single expression, for example 0x01,0x02,0x03");
        return ExitCode::from(2);
    }

    match rlp::parse(&input) {
        Ok(item) => {
            let encoded = rlp::encode(&item);
            println!("{}", rlp::to_hex(&encoded));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("parse error at byte {}: {}", error.offset, error.message);
            ExitCode::from(1)
        }
    }
}

fn print_usage() {
    eprintln!("usage: rlpenc <expression>");
    eprintln!("example: rlpenc 0x01,0x02,0x03");
    eprintln!("lists:   rlpenc '[0x01,0x02],0x03'");
}
