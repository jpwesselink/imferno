#![recursion_limit = "256"]

mod build_case;
mod build_wasm;
mod examples;
mod generate_codes_ts;
mod generate_docs;
mod generate_label_symbols;
mod generate_schema;
mod generate_types_ts;
mod html;
mod neutral_names;
mod rule_status;
mod standards;
mod test_scan;
mod testing;
mod traceability;
mod xsd_rules;

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("build-case") => build_case::run(args),
        Some("build-wasm") => build_wasm::run(),
        Some("generate-docs") => generate_docs::run(),
        Some("generate-schema") => generate_schema::run(),
        Some("generate-codes-ts") => generate_codes_ts::run(),
        Some("generate-types-ts") => generate_types_ts::run(),
        Some("generate-label-symbols") => generate_label_symbols::run(),
        Some("generate-xsd-rules") => xsd_rules::run(),
        Some("untested") => {
            let scan = test_scan::scan();
            let known = traceability::known_untested();
            for id in traceability::untested(&scan) {
                if known.contains(id.as_str()) {
                    println!("{id}");
                } else {
                    println!("{id} (not in xtask/known-untested.txt)");
                }
            }
            for u in &scan.unknown {
                println!("unknown rule in a test: {u}");
            }
        }
        Some("rule-status") => rule_status::run(args),
        Some("build-docs") => {
            build_wasm::run();
            generate_docs::run();
            generate_codes_ts::run();
        }
        Some(cmd) => {
            eprintln!("unknown command: {cmd}");
            usage();
            std::process::exit(1);
        }
        None => {
            usage();
            std::process::exit(1);
        }
    }
}

fn usage() {
    eprintln!("usage: cargo xtask <command>");
    eprintln!();
    eprintln!("commands:");
    eprintln!("  build-case         write test packages from builder recipes to test-data/generated/ (--list, --all, --validate)");
    eprintln!(
        "  build-wasm         build imferno-wasm (XML only and with MXF) and sync to docs/content/public/wasm*/"
    );
    eprintln!("  generate-docs      generate the docs data: standards, rule codes, testing numbers, traceability");
    eprintln!("  generate-schema    generate JSON Schema files into crates/imferno-core/npm/schema/schemas/");
    eprintln!("  generate-codes-ts  generate codes.js + codes.d.ts from validation-code enums");
    eprintln!(
        "  generate-types-ts  generate types.d.ts (NAPI + WASM) from the Rust types' JSON Schema"
    );
    eprintln!(
        "  generate-label-symbols  generate the symbol to UL table of the Labels register (crates/imferno-core/src/mxf/label_symbols.rs)"
    );
    eprintln!(
        "  generate-xsd-rules      generate the named schema rules from the vendored XSDs (crates/imferno-core/src/catalogue/xsd_named.rs)"
    );
    eprintln!("  untested           list the rules no test asserts on, and unknown rules in tests");
    eprintln!("  rule-status        per rule: requirement, interpretation, severity, tests, sample package or the reason it has none ([<spec>] [--json])");
    eprintln!("  build-docs         run build-wasm, generate-docs, and generate-codes-ts");
}
