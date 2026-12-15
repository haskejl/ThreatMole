use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::Path;

use tree_sitter::{Node, Parser, Tree};

#[derive(Debug)]
struct FunctionDef {
    parameters: Vec<String>,
    line: usize,
}

#[derive(Debug)]
struct FunctionCall {
    lines: Vec<usize>,
}

#[derive(Debug)]
struct ModuleBinding {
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
    module_bindings: HashMap<String, ModuleBinding>,
    function_calls: HashMap<String, FunctionCall>,
    function_defs: HashMap<String, FunctionDef>,
}

const JS_BUILTIN_FUNCTIONS: [&str; 7] = ["pattern.test", "console.error", "console.log", "next", 
    "Date.now", "JSON.stringify", "String"];

// Walk the syntax tree and collect definitions and calls.
fn analyze(
    node: Node,
    source_file: &mut SourceFile
) {
    
    let source = &source_file.source;
    let module_bindings = &mut source_file.module_bindings;
    let function_calls = &mut source_file.function_calls;
    let function_defs = &mut source_file.function_defs;

    match node.kind() {
        "function_declaration" => {
            let name: String;
            let mut parameters = Vec::new();
            let line = node.start_position().row + 1;

            match node.child_by_field_name("name") {
                None => {
                    eprintln!("Malformed function declaration on line {}", line);
                    name = "Malformed Function".to_string();
                },
                Some(name_node) => {
                    match name_node.utf8_text(source.as_bytes()) {
                        Err(e) => {
                            eprintln!("Malformed function declaration (invalid UTF-8) on line {}\n{}", line, e);
                            name = "Malformed Function (Bad UTF-8)".to_string();
                        }
                        Ok(node_text) => {
                            name = node_text.to_string();
                        }
                    }
                }
            }
            match node.child_by_field_name("parameters") {
                None => {eprintln!("Malformed function definition parameters on line {}", line)}
                Some(params_node) => {
                    for i in 0..params_node.named_child_count() {
                        let parameter = params_node.named_child(i.try_into().unwrap()).unwrap();

                        if parameter.kind() == "identifier" {
                            parameters.push(
                                parameter.utf8_text(source.as_bytes()).unwrap().to_string()
                            );
                        }
                    }
                }
            }

            function_defs.insert(name, FunctionDef {parameters, line});
        }

        "call_expression" => {
            if let Some(function_node) = node.child_by_field_name("function") {
                if function_node.kind() == "identifier" {
                    if let Ok(name) = function_node.utf8_text(source.as_bytes()) {
                        if name.to_string() == "require" {
                            let arguments = node.child_by_field_name("arguments")
                                .expect("Arguments not found in require")
                                .utf8_text(source.as_bytes()).expect("string not available");

                            module_bindings.insert(arguments[2..arguments.len()-2].to_string(),
                                ModuleBinding {
                                    line: node.start_position().row + 1,
                                }
                            );
                        }
                        else {
                            let name = abbreviate_function_call(name);
                            if let Some(call) = function_calls.get_mut(name) {
                                call.lines.push(node.start_position().row + 1);
                            } else {
                                function_calls.insert(name.to_string(), FunctionCall {
                                    lines: vec![node.start_position().row + 1],}
                                );
                            }
                        }
                            
                    }
                } else if function_node.kind() == "member_expression" {
                    // This should drop the parameters from the first-level method
                    // e.g.: db.prepare(...).all()
                    if let Ok(name) = function_node.utf8_text(source.as_bytes()) {
                        let name = abbreviate_function_call(name);
                        if let Some(call) = function_calls.get_mut(name) {
                            call.lines.push(node.start_position().row + 1);
                        } else {
                            function_calls.insert(name.to_string(), FunctionCall {
                                lines: vec![node.start_position().row + 1],}
                            );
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
            analyze(child, source_file);
        }
    }
}

/*fn load_module_source(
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
}*/

fn abbreviate_function_call(call_name: &str) -> &str {
    let mut length = call_name.len();
    
    match call_name.find("(") {
        None => {},
        Some(len) => {length = len;}
    }
    &call_name[0..length]
}

fn generate_call_graph(src_name: &str, target_source: &SourceFile) {
    println!("CALL GRAPH ANALYSIS");
    println!("  for {}", src_name);
    println!("====================");

    let mut unresolved = Vec::new();
    let mut js_defined = Vec::new();

    'next_call: for (call_name, call) in &target_source.function_calls {
        match target_source.function_defs.get(call_name) {
            None => {
                for i in 0..JS_BUILTIN_FUNCTIONS.len() {
                    if call_name == JS_BUILTIN_FUNCTIONS[i] {
                        js_defined.push(call_name);
                        continue 'next_call;
                    }
                }
                unresolved.push(call_name);
                /*println!("{} on line(s) {}", 
                    call_name, 
                    call.lines.iter().map(|n| n.to_string()).collect::<Vec<String>>().join(", ")
                );
                println!("  is unresolved");*/
            },
            Some(def) => {
                println!("{} on line(s) {}", 
                    call_name, 
                    call.lines.iter().map(|n| n.to_string()).collect::<Vec<String>>().join(", ")
                );
                println!("  is defined on {} as {}({})", def.line, call_name, def.parameters.join(", "));
            },
        }
    }

    println!();
    println!("Assumed defined by JavaScript:");
    for call_name in js_defined {
        let call = target_source.function_calls.get(call_name).unwrap();
        println!("  {} on line(s) {}", 
            call_name, 
            call.lines.iter().map(|n| n.to_string()).collect::<Vec<String>>().join(", ")
        );
    }

    println!();
    println!("Unresolved calls:");
    for call_name in unresolved {
        let call = target_source.function_calls.get(call_name).unwrap();
        println!("  {} on line(s) {}", 
            call_name, 
            call.lines.iter().map(|n| n.to_string()).collect::<Vec<String>>().join(", ")
        );
    }
}

fn print_results(
    modules: &HashMap<&str, Module>
) {
    println!("SOURCE CODE ANALYSIS");
    println!("====================");
    for (module_name, module) in modules {
        println!("{module_name}");
        for (source_name, source_file) in &module.sources {
            println!("  Has source: \n    {source_name}");
            println!("      Requires:");
            for (bind_name, binding) in &source_file.module_bindings {
                println!("        {} on line {}", bind_name, binding.line);
            }
            println!("      Defines:");
            for (def_name, def) in &source_file.function_defs {
                println!("        {}({}) on line {}", 
                    def_name, 
                    def.parameters.join(", "),
                    def.line
                );
            }
            println!("      Calls:");
            for (call_name, call) in &source_file.function_calls {
                println!("        {} on line(s) {}", 
                    call_name, 
                    call.lines.iter().map(|n| n.to_string()).collect::<Vec<String>>().join(", ")
                );
            }
        }
    }
    println!();
}

fn main() {
    // In the future this should not assume that the file is app.js if not specified 
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: cargo run <file_path/target_file.js>");
        return
    }

    let file_path = if &args[1][args[1].len()-3..args[1].len()] == ".js" {
            &args[1] 
        } 
        else { 
            if &args[1][args[1].len()-1..args[1].len()] == "/" {
                &format!("{}app.js", args[1])
            }
            else {
                &format!("{}/app.js", args[1])
            }
        };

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

    if tree.root_node().has_error() {
        println!("Warning: source contains syntax errors");
    }

    // Analyze the syntax tree.
    let mut modules = HashMap::new();

    let path_parts: Vec<&str> = file_path.split("/").collect();
    let user_app_name = path_parts.into_iter().rev().nth(1).unwrap();

    modules.insert(
        user_app_name, 
        Module{sources: HashMap::new()}
    );

    let core_app = modules.get_mut(user_app_name).unwrap();
    core_app.sources.insert(file_path.to_string(), 
        SourceFile {
            source: source.to_string(),
            tree: tree.clone(),
            function_calls: HashMap::new(),
            function_defs: HashMap::new(),
            module_bindings: HashMap::new()
        });

    analyze(tree.root_node(), core_app.sources.get_mut(file_path).unwrap());

    // Goal is to "lazy load", not loading any file until its required
    // app gives express() which is unresolved at this point
    // need to decide to check for matching require("express")
    //   if require("express") exists, load index.js
    //   else caution that express is called, but definition not resolved
    // look for module.exports for function definition
    //   if found, add it to list of functions
    //   if new require found, trace it to load file
    //   if neither found, print this as a case

    print_results(&modules);
    let core_app = modules.get(user_app_name).unwrap();
    generate_call_graph(user_app_name, &core_app.sources.get(file_path).unwrap());
}

