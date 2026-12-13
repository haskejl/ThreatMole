use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::Path;

use tree_sitter::{Node, Parser, Tree};

#[derive(Debug)]
struct FunctionDef {
    name: String,
    parameters: Vec<String>,
    line: usize,
}

#[derive(Debug)]
struct FunctionCall {
    name: String,
    line: usize,
}

#[derive(Debug)]
struct ModuleBinding {
    name: String,
    line: usize,
}

#[derive(Debug)]
struct Module {
    sources: HashMap<String, SourceFile>,
}

#[derive(Debug)]
struct SourceFile {
    source: String,
    tree: Tree,
}

// Extract the name and parameters from a function declaration.
fn get_function_definition(
    node: Node,
    source: &str,
) -> Option<FunctionDef> {
    let name_node = node.child_by_field_name("name")?;
    let params_node = node.child_by_field_name("parameters")?;

    let name = name_node.utf8_text(source.as_bytes()).ok()?.to_string();

    let mut parameters = Vec::new();

    for i in 0..params_node.named_child_count() {
        let parameter = params_node.named_child(i.try_into().unwrap())?;

        if parameter.kind() == "identifier" {
            parameters.push(
                parameter.utf8_text(source.as_bytes()).ok()?.to_string()
            );
        }
    }

    Some(FunctionDef {
        name,
        parameters,
        line: node.start_position().row + 1,
    })
}

// Walk the syntax tree and collect definitions and calls.
fn analyze(
    node: Node,
    source: &str,
    functions: &mut HashMap<String, FunctionDef>,
    calls: &mut Vec<FunctionCall>,
    modules: &mut HashMap<String, ModuleBinding>,
) {
    match node.kind() {
        "function_declaration" => {
            if let Some(definition) = get_function_definition(node, source) {
                functions.insert(definition.name.clone(), definition);
            }
        }

        "call_expression" => {
            if let Some(function_node) = node.child_by_field_name("function") {
                // Member expressions need to be built separately
                if function_node.kind() == "identifier" || function_node.kind() == "member_expression" {
                    if let Ok(name) = function_node.utf8_text(source.as_bytes()) {
                        if name.to_string() == "require" {
                            let arguments = node.child_by_field_name("arguments")
                                .expect("Arguments not found in require")
                                .utf8_text(source.as_bytes()).expect("string not available");

                            modules.insert(arguments[2..arguments.len()-2].to_string(),
                                ModuleBinding {
                                name: arguments[2..arguments.len()-2].to_string(),
                                line: node.start_position().row + 1,
                            });
                        }
                        else {
                            calls.push(FunctionCall {
                                name: name.to_string(),
                                line: node.start_position().row + 1,
                            });
                        }
                    }
                }
            }
        }

        _ => {}
    }

    // Visit every child node.
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            analyze(child, source, functions, calls, modules);
        }
    }
}

fn load_module_source(
    modules: &mut HashMap<String, Module>, 
    file_path: &str, 
    module_name: &str, 
    source_file_name: &str
) {
    let file_loc = format!("{file_path}node_modules/{module_name}/{source_file_name}");
    modules.entry(module_name.to_string())
        .or_insert(Module {sources: HashMap::new()});

    let module: &mut Module = modules.get_mut(module_name).unwrap();

    match module.sources.get(&file_loc) {
        Some(_) => {
            return
        },
        None => {
            let source = &*fs::read_to_string(&file_loc)
                .expect("Should have been able to read {file_loc}!");

            let mut parser = Parser::new();
            let language: tree_sitter::Language = tree_sitter_javascript::LANGUAGE.into();

            parser.set_language(&language)
                .expect("Could not load JavaScript grammar!");

            let tree = parser
                .parse(source, None)
                .expect("Could not parse source code");

            if tree.root_node().has_error() {
                println!("Warning: source contains syntax errors");
            }

            module.sources.insert(file_loc, 
                SourceFile {
                    source: source.to_string(),
                    tree: tree.clone()
                }
            );
        }
    }
}

fn print_results(
    functions: HashMap<String, FunctionDef>,
    calls: Vec<FunctionCall>,
    modules_referenced: HashMap<String, ModuleBinding>
) {
    println!("SOURCE CODE ANALYSIS");
    println!("====================");

    for (_, module) in &modules_referenced {
        println!();
        println!("Module imported:");
        println!("  Name:        {}", module.name);
        println!("  Defined at:  line {}", module.line);
    }

    for call in &calls {
        if let Some(definition) = functions.get(&call.name) {
            println!();
            println!("Function definition:");
            println!("  Name:       {}", definition.name);
            println!("  Parameters: {:?}", definition.parameters);
            println!("  Defined at: line {}", definition.line);

            println!("Function call:");
            println!("  Name:       {}", call.name);
            println!("  Called at:  line {}", call.line);

            println!("Relationship:");
            println!(
                "  Call on line {} -> definition on line {}",
                call.line, definition.line
            );
        } else if let Some(module) = modules_referenced.get(&call.name) {
            println!();
            println!("Assumed function call:");
            println!("  Name:       {}", call.name);
            println!("  Called at:  line {}", call.line);

            println!("Relationship:");
            println!(
                "  Call on line {} -> assumed method from line {}",
                call.line, module.line
            );
        } else {
            println!(
                "Unresolved call: {} at line {}",
                call.name, call.line
            );
        }
    }
        /*for (module_name, module) in &modules {
        println!("\n=========");
        println!(" {}", module_name);
        for(source_loc, source) in &module.sources {
            println!("{}", source_loc);
        }
    }*/
}

fn main() {
    // Currently the argument must be the directory that the file resides in.
    // In the future it should not assume that the file is app.js and allow things
    // such as index.js
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: cargo run <file_path>");
        return;
    }

    let file_path = if &args[1][args[1].len()-3..args[1].len()] == ".js" { &args[1] } 
        else { &format!("{}/app.js", args[1])};

    if !Path::new(file_path).exists() {
        eprintln!("File does not exist: {}", file_path);
        return
    }

    // Read the Source code
    let source = &*fs::read_to_string(file_path)
        .expect("Should have been able to read the file!");

    // Create and configure the JavaScript parser.
    let mut parser = Parser::new();

    let language: tree_sitter::Language =
        tree_sitter_javascript::LANGUAGE.into();

    parser.set_language(&language)
        .expect("Could not load JavaScript grammar");

    // Parse the source code.
    let tree = parser.parse(source, None)
        .expect("Could not parse source code");

    let root = tree.root_node();

    if root.has_error() {
        println!("Warning: source contains syntax errors");
    }

    // Analyze the syntax tree.
    let mut functions = HashMap::new();
    let mut calls = Vec::new();
    let mut modules_referenced = HashMap::new();

    analyze(root, source, &mut functions, &mut calls, &mut modules_referenced);

    // Goal is to "lazy load", not loading any file until its required
    // app gives express() which is unresolved at this point
    // need to decide to check for matching require("express")
    //   if require("express") exists, load index.js
    //   else caution that express is called, but definition not resolved
    // look for module.exports for function definition
    //   if found, add it to list of functions
    //   if new require found, trace it to load file
    //   if neither found, print this as a case

    print_results(functions, calls, modules_referenced);
}

