mod ast;
mod parser;
mod semantic;
mod codegen;

use clap::{Parser, Subcommand};
use chumsky::Parser as ChumskyParser;
use std::fs;
use ariadne::{Report, ReportKind, Label, Source, Color, Fmt};

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Compiles a Kinetic-DSL file into Solidity
    Compile {
        /// The input .kin file
        input: String,
        /// The output .sol file
        #[arg(short, long)]
        output: Option<String>,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match &cli.command {
        Commands::Compile { input, output } => {
            let src = fs::read_to_string(input)
                .map_err(|e| anyhow::anyhow!("Failed to read file {}: {}", input, e))?;

            // 1. Parse
            let parser = parser::parser();
            let program = match parser.parse(&src).into_result() {
                Ok(prog) => prog,
                Err(errs) => {
                    for e in errs {
                        Report::build(ReportKind::Error, (input.clone(), e.span().into_range()))
                            .with_message(e.to_string())
                            .with_label(
                                Label::new((input.clone(), e.span().into_range()))
                                    .with_message(e.reason().to_string())
                                    .with_color(Color::Red),
                            )
                            .finish()
                            .print((input.clone(), Source::from(&src)))
                            .unwrap();
                    }
                    anyhow::bail!("Compilation failed during parsing.");
                }
            };

            // 2. Semantic Analysis
            let mut analyzer = semantic::SemanticAnalyzer::new();
            if let Err(errs) = analyzer.analyze(&program) {
                for e in errs {
                    eprintln!("Semantic Error: {}", e);
                }
                anyhow::bail!("Compilation failed during semantic analysis.");
            }

            // 3. Code Generation
            let generator = codegen::CodeGenerator::new();
            let sol = generator.generate(&program);

            // 4. Output
            let out_file = output.clone().unwrap_or_else(|| {
                let path = std::path::Path::new(input);
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                format!("{}.sol", stem)
            });

            fs::write(&out_file, sol)?;
            println!("Successfully compiled {} -> {}", input, out_file);
        }
    }

    Ok(())
}
