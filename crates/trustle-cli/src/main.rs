mod hooks;
mod living;
mod mcp;
mod server;
mod service;
mod skill;
use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use service::{api, config};
use std::{fs, path::PathBuf, process::ExitCode};
use trustle_check::{response, DEPTH, LIMIT};

#[derive(Parser)]
#[command(
    name = "trustle",
    version,
    about = "設計の抜け道を調べ、人が図で確認するためのツール"
)]
struct Cli {
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    Living {
        #[command(subcommand)]
        action: living::Action,
    },
    Hooks {
        #[command(subcommand)]
        action: hooks::Action,
    },
    Spec {
        #[arg(long,default_value="text",value_parser=["text","json"])]
        format: String,
    },
    Check {
        file: PathBuf,
        #[arg(long,default_value_t=LIMIT)]
        max_states: usize,
        #[arg(long,default_value_t=DEPTH)]
        max_depth: usize,
        #[arg(long)]
        strict: bool,
    },
    Suggest {
        file: PathBuf,
    },
    Simulate {
        file: PathBuf,
        #[arg(long, value_delimiter = ',')]
        events: Vec<String>,
    },
    Explain {
        file: PathBuf,
        #[arg(long,default_value="text",value_parser=["text","md"])]
        format: String,
    },
    Export {
        file: PathBuf,
        #[arg(long,value_parser=["lean","rattle"])]
        target: String,
        #[arg(short = 'o', long)]
        output: Option<PathBuf>,
    },
    Prove {
        file: PathBuf,
        #[arg(long,default_value="lean",value_parser=["lean","rattle"])]
        target: String,
        #[arg(long,default_value="fake",value_parser=["fake","docker","local","ssh"])]
        worker: String,
    },
    Selftest {
        #[arg(long)]
        only: Option<String>,
    },
    Serve {
        file: Option<PathBuf>,
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, default_value_t = 3456)]
        port: u16,
        #[arg(long, requires = "file")]
        watch: bool,
        #[arg(long)]
        options: Option<PathBuf>,
    },
    Mcp {
        #[arg(long)]
        file: Option<PathBuf>,
    },
    Skill {
        #[command(subcommand)]
        action: Skill,
    },
    Doctor,
}
#[derive(Subcommand)]
enum Skill {
    /// 同梱スキルのファイルを標準出力に出す
    Print {
        #[arg(long,default_value="trustle",value_parser=skill::NAMES)]
        skill: String,
        /// スキル内のパス（例 references/gotchas.md）
        #[arg(long, default_value = "SKILL.md")]
        file: String,
    },
    #[command(after_help = skill::HELP)]
    Install {
        #[arg(long,value_parser=["claude","codex","agents","project"])]
        target: Option<String>,
        /// 変更済みのファイルも対象にする
        #[arg(long)]
        force: bool,
    },
    #[command(after_help = skill::HELP)]
    Uninstall {
        #[arg(long,value_parser=["claude","codex","agents","project"])]
        target: Option<String>,
        /// 変更済みのファイルも対象にする
        #[arg(long)]
        force: bool,
    },
}
fn read(path: &std::path::Path) -> std::io::Result<String> {
    fs::read_to_string(path)
        .map_err(|e| std::io::Error::new(e.kind(), format!("{} {e}", path.display())))
}
fn finish(r: Value, json: bool) -> ExitCode {
    if json {
        println!("{r}")
    } else if let Some(s) = r["data"]["text"].as_str() {
        print!("{s}");
        if !s.ends_with('\n') {
            println!()
        }
    } else if let Some(options) = r["data"]["options"].as_array() {
        if options.is_empty() {
            println!("自動で提案できる修正はありません。")
        }
        for p in options {
            let mark = if p["recommended"] == true {
                "（おすすめ）"
            } else {
                ""
            };
            println!(
                "{}{}　{}",
                p["label"].as_str().unwrap(),
                mark,
                p["title"].as_str().unwrap()
            );
            for line in p["diff"]["summary_ja"].as_array().unwrap() {
                println!("  {}", line.as_str().unwrap());
            }
            println!(
                "  残るエラー {} 件・注意 {} 件",
                p["check"]["errors"], p["check"]["warnings"]
            );
        }
    } else if let Some(files) = r["data"]["files"].as_object() {
        for (path, s) in files {
            println!("--- {path} ---\n{}", s.as_str().unwrap())
        }
    } else {
        println!("{}", serde_json::to_string_pretty(&r).unwrap())
    }
    ExitCode::from(if r["status"] == "worker_error" {
        3
    } else if r["diagnostics"][0]["code"] == "CONFIG" {
        2
    } else if r["ok"] == false {
        1
    } else {
        0
    })
}
async fn run(cli: Cli) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut json = cli.json;
    let r = match cli.command {
        Cmd::Living { action } => living::command(action, json)
            .await
            .unwrap_or_else(|e| config(&e.to_string())),
        Cmd::Hooks { action } => hooks::run(action),
        Cmd::Spec { format } => {
            json |= format == "json";
            api("spec", &json!({}), None, "")
        }
        Cmd::Check {
            file,
            max_states,
            max_depth,
            strict,
        } => match trustle_core::parse(&read(&file)?) {
            Ok(m) => trustle_check::check(&m, max_states, max_depth, strict),
            Err(e) => trustle_check::syntax(e),
        },
        Cmd::Suggest { file } => trustle_check::suggest(&read(&file)?, &json!({})),
        Cmd::Simulate { file, events } => api(
            "simulate",
            &json!({"events":events}),
            Some(&read(&file)?),
            "",
        ),
        Cmd::Explain { file, format } => {
            let mut r = api("explain", &json!({}), Some(&read(&file)?), "");
            if format == "md" && r["ok"] == true {
                r["data"]["text"] = json!(format!(
                    "# {}\n\n- {}",
                    r["data"]["title"].as_str().unwrap(),
                    r["data"]["text"].as_str().unwrap().replace('\n', "\n- ")
                ))
            }
            r
        }
        Cmd::Export {
            file,
            target,
            output,
        } => {
            let r = api("export", &json!({"target":target}), Some(&read(&file)?), "");
            if let (Some(dir), Some(files)) = (output, r["data"]["files"].as_object()) {
                for (name, value) in files {
                    let path = dir.join(name);
                    fs::create_dir_all(path.parent().unwrap())?;
                    fs::write(path, value.as_str().unwrap())?
                }
            }
            r
        }
        Cmd::Prove {
            file,
            target,
            worker,
        } => {
            let r = api(
                "prove",
                &json!({"target":target,"worker":worker}),
                Some(&read(&file)?),
                "",
            );
            if target == "rattle" {
                living::sync(Some(&file), Some(&r))
            }
            r
        }
        Cmd::Selftest { only } => living::selftest(only.as_deref()),
        Cmd::Doctor => trustle_worker::doctor(),
        Cmd::Skill { action } => match action {
            Skill::Print { skill, file } => skill::print(&skill, &file),
            Skill::Install { target, force } => skill::change(target, true, force),
            Skill::Uninstall { target, force } => skill::change(target, false, force),
        },
        Cmd::Serve {
            file,
            host,
            port,
            watch,
            options,
        } => {
            let src = file.as_deref().map(read).transpose()?;
            let initial = options
                .as_deref()
                .map(read)
                .transpose()?
                .map(|s| serde_json::from_str(&s))
                .transpose()?;
            let (app, handle) = match server::start(&host, port, src, file, watch, initial).await {
                Ok(server) => server,
                Err(report) => return Ok(finish(report, json)),
            };
            let base = app.base;
            if json {
                println!("{}", response(json!({"url":base})))
            } else {
                println!("{base}")
            }
            handle.await??;
            return Ok(ExitCode::SUCCESS);
        }
        Cmd::Mcp { file } => {
            let src = file.as_deref().map(read).transpose()?;
            let (app, _handle) = server::start("127.0.0.1", 0, src, file.clone(), true, None)
                .await
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            tokio::task::spawn_blocking(move || mcp::stdio(file, app)).await??;
            return Ok(ExitCode::SUCCESS);
        }
    };
    Ok(finish(r, json))
}
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os()
        .skip(1)
        .filter(|s| s != "--json")
        .collect();
    if args.first().is_some_and(|s| s == "living") && args.get(1).is_some_and(|s| s == "hook") {
        if let Ok(Cli {
            command:
                Cmd::Living {
                    action: living::Action::Hook { cli },
                },
            ..
        }) = Cli::try_parse()
        {
            std::panic::set_hook(Box::new(|_| {}));
            let _ = std::panic::catch_unwind(|| living::hook(cli));
        }
        return ExitCode::SUCCESS;
    }
    execute()
}
#[tokio::main]
async fn execute() -> ExitCode {
    let json = std::env::args_os().any(|a| a == "--json");
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) if e.use_stderr() && json => return finish(config(&e.to_string()), true),
        Err(e) => e.exit(),
    };
    let stdio = matches!(cli.command, Cmd::Mcp { .. });
    run(cli).await.unwrap_or_else(|e| {
        if stdio {
            eprintln!("{e}");
            ExitCode::from(2)
        } else {
            finish(config(&e.to_string()), json)
        }
    })
}
