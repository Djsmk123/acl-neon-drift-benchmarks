use serde_json::{json, Value};
mod ast;
mod author;
mod check;
mod eval;
mod gate;
mod hook;
use ast::{ident, path_ok};
use check::compile;
use eval::execute;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read},
};

type Result<T> = std::result::Result<T, String>;

fn digest(value: &Value) -> String {
    format!("{:x}", Sha256::digest(value.to_string().as_bytes()))
}
fn read(path: &str) -> Result<String> {
    fs::read_to_string(path).map_err(|err| format!("{path}: {err}"))
}
fn parse(data: &str) -> Result<Value> {
    serde_json::from_str(data).map_err(|err| err.to_string())
}
const USAGE: &str = "usage: acl COMMAND [ARGS]
  acl init SPEC [--lang 0.2]
  acl update APPROVED CHANGE CASES
  acl validate-update APPROVED PROPOSED CASES
  acl gate CONTRACT BASELINE CANDIDATE VALIDATOR ADAPTER [--commit DEST]
  acl check|build CONTRACT
  acl run CONTRACT INPUT PROPOSALS|-
  acl verify|replay RECORD
  acl hook start | hook pre CONTRACT | hook stop CONTRACT INPUT [OUTPUT | --collector PROGRAM]  (hook JSON on stdin)
  acl --help | -h
";
fn cli(args: &[String]) -> Result<bool> {
    match args {
        [flag] if flag == "--help" || flag == "-h" => print!("{USAGE}"),
        [cmd, spec] if cmd == "init" => {
            print!("{}", author::generate(&parse(&read(spec)?)?, ast::Lang::V1)?);
        }
        [cmd, spec, flag, version] if cmd == "init" && flag == "--lang" && version == "0.2" => {
            print!("{}", author::generate(&parse(&read(spec)?)?, ast::Lang::V2)?);
        }
        [cmd, approved, change, cases] if cmd == "update" || cmd == "validate-update" => {
            let old = read(approved)?;
            let proposed = if cmd == "update" { author::extend(&old, &read(change)?)? } else { read(change)? };
            let evidence = author::verify(&old, &proposed, &parse(&read(cases)?)?)?;
            if cmd == "update" { print!("{proposed}"); } else { println!("{evidence}"); }
        }
        [cmd, contract, baseline, candidate, validator, adapter] if cmd == "gate" => {
            return gate::run(contract, baseline, candidate, validator, adapter,None)
        }
        [cmd, contract, baseline, candidate, validator, adapter, flag, dest] if cmd == "gate" && flag == "--commit" => {
            return gate::run(contract, baseline, candidate, validator, adapter,Some(dest))
        }
        [cmd,path] if cmd == "check" || cmd == "build" => {
            let source = read(path)?;
            if gate::artifact_source(&source) {
                println!("{}",gate::compile(&source)?.json());
                return Ok(true)
            }
            println!("{}",compile(&source)?.json());
        }
        [cmd,path,params,agent] if cmd == "run" => {
            let source = read(path)?;
            let input = parse(&read(params)?)?;
            let mut data = String::new();
            if agent == "-" {io::stdin().read_to_string(&mut data).map_err(|err| err.to_string())?;} else {data = read(agent)?;}
            let proposals = parse(&data)?;
            let receipt = execute(&source,&input,&proposals)?;
            println!("{}",json!({"version":1,"source":source,"input":input,"proposals":proposals,"receipt":receipt}));
            return Ok(receipt["status"] == "VERIFIED")
        }
        [cmd,path] if cmd == "verify" || cmd == "replay" => {
            let record = parse(&read(path)?)?;
            if record["version"] != 1 {return Err("unknown record version".into())}
            let receipt = execute(record["source"].as_str().ok_or("missing source")?,&record["input"],&record["proposals"])?;
            if receipt != record["receipt"] {return Err("receipt mismatch".into())}
            println!("{receipt}");
            return Ok(receipt["status"] == "VERIFIED")
        }
        [cmd, event, rest @ ..] if cmd == "hook" => {
            let mut data = String::new();
            io::stdin().read_to_string(&mut data).map_err(|err| err.to_string())?;
            let payload = parse(&data)?;
            let decision = match (event.as_str(), rest) {
                ("start", []) => hook::start(&payload)?,
                ("pre", [contract]) => hook::pre(contract, &payload)?,
                ("stop", [contract, input]) => hook::stop(contract, input, hook::Outputs::None, &payload)?,
                ("stop", [contract, input, flag, program]) if flag == "--collector" => {
                    hook::stop(contract, input, hook::Outputs::Collector(program), &payload)?
                }
                ("stop", [contract, input, output]) => hook::stop(contract, input, hook::Outputs::File(output), &payload)?,
                _ => return Err("usage: acl hook start | hook pre CONTRACT | hook stop CONTRACT INPUT [OUTPUT | --collector PROGRAM]  (hook JSON on stdin)".into()),
            };
            match decision {
                hook::Decision::Allow(note) => eprintln!("{note}"),
                hook::Decision::Block(reason) => {
                    eprintln!("{reason}");
                    std::process::exit(2)
                }
            }
        }
        _ => return Err(USAGE.trim_end().into()),
    }
    Ok(true)
}
fn main() {
    match cli(&env::args().skip(1).collect::<Vec<_>>()) {
        Ok(true) => (),
        Ok(false) => std::process::exit(1),
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(2)
        }
    }
}
