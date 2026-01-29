use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use globset::{Glob, GlobSet, GlobSetBuilder};
use rustpython_parser::{ast, Parse};
use rustpython_parser::ast::Ranged;
use rustpython_parser::source_code::LineIndex;
use rustpython_parser::text_size::TextRange;
use serde::Deserialize;

const PG001: &str = "PG001";
const PG002: &str = "PG002";
const PG003: &str = "PG003";
const MESSAGE: &str = "Do not use dict or TypedDict; use a Pydantic model";
const FIX_PG001: &str = "Replace TypedDict with BaseModel.";
const FIX_PG002: &str = "Replace dict[...] with a model type.";
const FIX_PG003: &str = "Return a model type.";
const EXAMPLE_PG001: &str = "from pydantic import BaseModel; class User(BaseModel): id: int";
const EXAMPLE_PG002: &str = "class User(BaseModel): id: int; def save(user: User) -> None: ...";
const EXAMPLE_PG003: &str = "class User(BaseModel): id: int; def build() -> User: ...";
const DEFAULT_EXCLUDES: [&str; 2] = ["**/tests/**", "**/migrations/**"];

#[derive(Debug, Clone)]
struct Diagnostic {
    range: TextRange,
    code: &'static str,
}

impl Diagnostic {
    fn new(range: TextRange, code: &'static str) -> Self {
        Self {
            range,
            code,
        }
    }
}

fn main() {
    let mut config_path: Option<PathBuf> = None;
    let mut files = Vec::new();

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" {
            if let Some(value) = args.next() {
                config_path = Some(PathBuf::from(value));
            }
            continue;
        }
        if let Some(value) = arg.strip_prefix("--config=") {
            config_path = Some(PathBuf::from(value));
            continue;
        }
        files.push(arg);
    }

    if files.is_empty() {
        return;
    }

    let config = match load_config(config_path.as_deref()) {
        Ok(config) => config,
        Err(err) => {
            eprintln!("pydantic-guard: failed to load config: {}", err);
            std::process::exit(2);
        }
    };

    let mut had_violation = false;
    let mut had_internal_error = false;

    for file in files {
        let path = PathBuf::from(&file);
        if config.is_excluded(&path) {
            continue;
        }
        if !is_python_file(&path) {
            continue;
        }

        let contents = match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(err) => {
                eprintln!("pydantic-guard: failed to read {}: {}", path.display(), err);
                had_internal_error = true;
                continue;
            }
        };

        let rendered = match lint_contents(&contents, &path, &config) {
            Ok(rendered) => rendered,
            Err(err) => {
                eprintln!("pydantic-guard: failed to parse {}: {}", path.display(), err);
                had_internal_error = true;
                continue;
            }
        };

        if rendered.is_empty() {
            continue;
        }

        for line in rendered {
            println!("{line}");
        }
        had_violation = true;
    }

    let exit_code = if had_internal_error {
        2
    } else if had_violation {
        1
    } else {
        0
    };

    std::process::exit(exit_code);
}

#[derive(Debug, Deserialize, Default)]
struct PyProject {
    tool: Option<ToolSection>,
}

#[derive(Debug, Deserialize, Default)]
struct ToolSection {
    #[serde(rename = "pydantic-guard")]
    pydantic_guard: Option<ConfigFile>,
}

#[derive(Debug, Deserialize, Default)]
struct ConfigFile {
    exclude: Option<Vec<String>>,
    ignore: Option<Vec<String>>,
    #[serde(rename = "respect-default-excludes")]
    respect_default_excludes: Option<bool>,
}

#[derive(Debug, Default)]
struct RunConfig {
    excludes: GlobSet,
    ignored_rules: HashSet<String>,
}

impl RunConfig {
    fn is_excluded(&self, path: &Path) -> bool {
        self.excludes.is_match(path)
    }

    fn ignores_rule(&self, code: &str) -> bool {
        self.ignored_rules.contains(code)
    }
}

fn load_config(config_path: Option<&Path>) -> Result<RunConfig, String> {
    let path = if let Some(config_path) = config_path {
        Some(config_path.to_path_buf())
    } else {
        find_pyproject(&env::current_dir().map_err(|err| err.to_string())?)
    };

    let config_file = if let Some(path) = path {
        let contents = fs::read_to_string(&path)
            .map_err(|err| format!("{}: {}", path.display(), err))?;
        let pyproject: PyProject = toml::from_str(&contents)
            .map_err(|err| format!("{}: {}", path.display(), err))?;
        pyproject
            .tool
            .and_then(|tool| tool.pydantic_guard)
            .unwrap_or_default()
    } else {
        ConfigFile::default()
    };

    build_config(config_file)
}

fn find_pyproject(start: &Path) -> Option<PathBuf> {
    let mut current = Some(start);
    while let Some(path) = current {
        let candidate = path.join("pyproject.toml");
        if candidate.exists() {
            return Some(candidate);
        }
        current = path.parent();
    }
    None
}

fn build_config(config_file: ConfigFile) -> Result<RunConfig, String> {
    let mut builder = GlobSetBuilder::new();
    let respect_defaults = config_file.respect_default_excludes.unwrap_or(true);
    if respect_defaults {
        for pattern in DEFAULT_EXCLUDES {
            builder.add(Glob::new(pattern).map_err(|err| err.to_string())?);
        }
    }
    if let Some(patterns) = &config_file.exclude {
        for pattern in patterns {
            builder.add(Glob::new(pattern).map_err(|err| err.to_string())?);
        }
    }
    let excludes = builder.build().map_err(|err| err.to_string())?;

    let ignored_rules = config_file
        .ignore
        .unwrap_or_default()
        .into_iter()
        .map(|rule| rule.trim().to_uppercase())
        .collect();

    Ok(RunConfig {
        excludes,
        ignored_rules,
    })
}

fn lint_contents(contents: &str, path: &Path, config: &RunConfig) -> Result<Vec<String>, String> {
    let suite = ast::Suite::parse(contents, path.to_string_lossy().as_ref())
        .map_err(|err| err.to_string())?;
    let mut diagnostics = Vec::new();
    collect_suite_diagnostics(&suite, &mut diagnostics);

    let lines: Vec<&str> = contents.lines().collect();
    let line_index = LineIndex::from_source_text(contents);
    let mut rendered = Vec::new();

    for diagnostic in diagnostics {
        let start = diagnostic.range.start();
        let location = line_index.source_location(start, contents);
        let line = location.row.to_usize();
        let col = location.column.to_usize();
        if config.ignores_rule(diagnostic.code) {
            continue;
        }
        if is_suppressed(&lines, line, diagnostic.code) {
            continue;
        }
        rendered.push(format!(
            "{}:{}:{} {} {} Fix: {} Example: {}",
            path.display(),
            line,
            col,
            diagnostic.code,
            diagnostic_message(diagnostic.code),
            diagnostic_fix(diagnostic.code),
            diagnostic_example(diagnostic.code)
        ));
    }

    Ok(rendered)
}

fn is_python_file(path: &Path) -> bool {
    matches!(path.extension().and_then(|ext| ext.to_str()), Some("py"))
}

fn is_suppressed(lines: &[&str], line: usize, code: &str) -> bool {
    if line == 0 || line > lines.len() {
        return false;
    }
    let text = lines[line - 1];
    if !text.contains("noqa") {
        return false;
    }
    text.contains(code)
}

fn diagnostic_message(code: &str) -> &'static str {
    match code {
        PG001 => "Do not use TypedDict for domain data; use a Pydantic model instead.",
        PG002 => "Do not use dict[...] or Dict[...] in type annotations; use a Pydantic model instead.",
        PG003 => "Do not return dict[...] or Dict[...] in type annotations; return a Pydantic model instead.",
        _ => MESSAGE,
    }
}

fn diagnostic_fix(code: &str) -> &'static str {
    match code {
        PG001 => FIX_PG001,
        PG002 => FIX_PG002,
        PG003 => FIX_PG003,
        _ => "Replace dict/TypedDict with a Pydantic model.",
    }
}

fn diagnostic_example(code: &str) -> &'static str {
    match code {
        PG001 => EXAMPLE_PG001,
        PG002 => EXAMPLE_PG002,
        PG003 => EXAMPLE_PG003,
        _ => EXAMPLE_PG001,
    }
}

fn collect_suite_diagnostics(suite: &[ast::Stmt], diagnostics: &mut Vec<Diagnostic>) {
    for stmt in suite {
        collect_stmt_diagnostics(stmt, diagnostics);
    }
}

fn collect_stmt_diagnostics(stmt: &ast::Stmt, diagnostics: &mut Vec<Diagnostic>) {
    match stmt {
        ast::Stmt::ClassDef(class_def) => {
            if class_def.bases.iter().any(is_typed_dict_base) {
                diagnostics.push(Diagnostic::new(class_def.range.clone(), PG001));
            }
            collect_suite_diagnostics(&class_def.body, diagnostics);
        }
        ast::Stmt::FunctionDef(function_def) => {
            collect_args_diagnostics(&function_def.args, diagnostics);
            if let Some(returns) = &function_def.returns {
                collect_dict_subscripts(returns, PG003, diagnostics);
            }
            collect_suite_diagnostics(&function_def.body, diagnostics);
        }
        ast::Stmt::AsyncFunctionDef(function_def) => {
            collect_args_diagnostics(&function_def.args, diagnostics);
            if let Some(returns) = &function_def.returns {
                collect_dict_subscripts(returns, PG003, diagnostics);
            }
            collect_suite_diagnostics(&function_def.body, diagnostics);
        }
        ast::Stmt::AnnAssign(ann_assign) => {
            collect_dict_subscripts(&ann_assign.annotation, PG002, diagnostics);
        }
        ast::Stmt::If(stmt_if) => {
            collect_suite_diagnostics(&stmt_if.body, diagnostics);
            collect_suite_diagnostics(&stmt_if.orelse, diagnostics);
        }
        ast::Stmt::For(stmt_for) => {
            collect_suite_diagnostics(&stmt_for.body, diagnostics);
            collect_suite_diagnostics(&stmt_for.orelse, diagnostics);
        }
        ast::Stmt::AsyncFor(stmt_for) => {
            collect_suite_diagnostics(&stmt_for.body, diagnostics);
            collect_suite_diagnostics(&stmt_for.orelse, diagnostics);
        }
        ast::Stmt::While(stmt_while) => {
            collect_suite_diagnostics(&stmt_while.body, diagnostics);
            collect_suite_diagnostics(&stmt_while.orelse, diagnostics);
        }
        ast::Stmt::With(stmt_with) => {
            collect_suite_diagnostics(&stmt_with.body, diagnostics);
        }
        ast::Stmt::AsyncWith(stmt_with) => {
            collect_suite_diagnostics(&stmt_with.body, diagnostics);
        }
        ast::Stmt::Try(stmt_try) => {
            collect_suite_diagnostics(&stmt_try.body, diagnostics);
            collect_suite_diagnostics(&stmt_try.orelse, diagnostics);
            collect_suite_diagnostics(&stmt_try.finalbody, diagnostics);
            for handler in &stmt_try.handlers {
                let ast::ExceptHandler::ExceptHandler(handler) = handler;
                collect_suite_diagnostics(&handler.body, diagnostics);
            }
        }
        ast::Stmt::TryStar(stmt_try) => {
            collect_suite_diagnostics(&stmt_try.body, diagnostics);
            collect_suite_diagnostics(&stmt_try.orelse, diagnostics);
            collect_suite_diagnostics(&stmt_try.finalbody, diagnostics);
            for handler in &stmt_try.handlers {
                let ast::ExceptHandler::ExceptHandler(handler) = handler;
                collect_suite_diagnostics(&handler.body, diagnostics);
            }
        }
        ast::Stmt::Match(stmt_match) => {
            for case in &stmt_match.cases {
                collect_suite_diagnostics(&case.body, diagnostics);
            }
        }
        _ => {}
    }
}

fn collect_args_diagnostics(args: &ast::Arguments, diagnostics: &mut Vec<Diagnostic>) {
    for arg in args
        .posonlyargs
        .iter()
        .chain(args.args.iter())
        .chain(args.kwonlyargs.iter())
    {
        if let Some(annotation) = &arg.def.annotation {
            collect_dict_subscripts(annotation, PG002, diagnostics);
        }
    }

    if let Some(vararg) = &args.vararg {
        if let Some(annotation) = &vararg.annotation {
            collect_dict_subscripts(annotation, PG002, diagnostics);
        }
    }

    if let Some(kwarg) = &args.kwarg {
        if let Some(annotation) = &kwarg.annotation {
            collect_dict_subscripts(annotation, PG002, diagnostics);
        }
    }
}

fn collect_dict_subscripts(expr: &ast::Expr, code: &'static str, diagnostics: &mut Vec<Diagnostic>) {
    if is_dict_subscript(expr) {
        diagnostics.push(Diagnostic::new(expr.range(), code));
    }

    match expr {
        ast::Expr::BoolOp(expr) => {
            for value in &expr.values {
                collect_dict_subscripts(value, code, diagnostics);
            }
        }
        ast::Expr::NamedExpr(expr) => {
            collect_dict_subscripts(&expr.target, code, diagnostics);
            collect_dict_subscripts(&expr.value, code, diagnostics);
        }
        ast::Expr::BinOp(expr) => {
            collect_dict_subscripts(&expr.left, code, diagnostics);
            collect_dict_subscripts(&expr.right, code, diagnostics);
        }
        ast::Expr::UnaryOp(expr) => {
            collect_dict_subscripts(&expr.operand, code, diagnostics);
        }
        ast::Expr::Lambda(expr) => {
            collect_dict_subscripts(&expr.body, code, diagnostics);
        }
        ast::Expr::IfExp(expr) => {
            collect_dict_subscripts(&expr.test, code, diagnostics);
            collect_dict_subscripts(&expr.body, code, diagnostics);
            collect_dict_subscripts(&expr.orelse, code, diagnostics);
        }
        ast::Expr::Dict(expr) => {
            for key in &expr.keys {
                if let Some(key) = key {
                    collect_dict_subscripts(key, code, diagnostics);
                }
            }
            for value in &expr.values {
                collect_dict_subscripts(value, code, diagnostics);
            }
        }
        ast::Expr::Set(expr) => {
            for elt in &expr.elts {
                collect_dict_subscripts(elt, code, diagnostics);
            }
        }
        ast::Expr::ListComp(expr) => {
            collect_dict_subscripts(&expr.elt, code, diagnostics);
            for generator in &expr.generators {
                collect_comprehension(generator, code, diagnostics);
            }
        }
        ast::Expr::SetComp(expr) => {
            collect_dict_subscripts(&expr.elt, code, diagnostics);
            for generator in &expr.generators {
                collect_comprehension(generator, code, diagnostics);
            }
        }
        ast::Expr::DictComp(expr) => {
            collect_dict_subscripts(&expr.key, code, diagnostics);
            collect_dict_subscripts(&expr.value, code, diagnostics);
            for generator in &expr.generators {
                collect_comprehension(generator, code, diagnostics);
            }
        }
        ast::Expr::GeneratorExp(expr) => {
            collect_dict_subscripts(&expr.elt, code, diagnostics);
            for generator in &expr.generators {
                collect_comprehension(generator, code, diagnostics);
            }
        }
        ast::Expr::Await(expr) => {
            collect_dict_subscripts(&expr.value, code, diagnostics);
        }
        ast::Expr::Yield(expr) => {
            if let Some(value) = &expr.value {
                collect_dict_subscripts(value, code, diagnostics);
            }
        }
        ast::Expr::YieldFrom(expr) => {
            collect_dict_subscripts(&expr.value, code, diagnostics);
        }
        ast::Expr::Compare(expr) => {
            collect_dict_subscripts(&expr.left, code, diagnostics);
            for comparator in &expr.comparators {
                collect_dict_subscripts(comparator, code, diagnostics);
            }
        }
        ast::Expr::Call(expr) => {
            collect_dict_subscripts(&expr.func, code, diagnostics);
            for arg in &expr.args {
                collect_dict_subscripts(arg, code, diagnostics);
            }
            for keyword in &expr.keywords {
                collect_dict_subscripts(&keyword.value, code, diagnostics);
            }
        }
        ast::Expr::FormattedValue(expr) => {
            collect_dict_subscripts(&expr.value, code, diagnostics);
            if let Some(format_spec) = &expr.format_spec {
                collect_dict_subscripts(format_spec, code, diagnostics);
            }
        }
        ast::Expr::JoinedStr(expr) => {
            for value in &expr.values {
                collect_dict_subscripts(value, code, diagnostics);
            }
        }
        ast::Expr::Attribute(expr) => {
            collect_dict_subscripts(&expr.value, code, diagnostics);
        }
        ast::Expr::Subscript(expr) => {
            collect_dict_subscripts(&expr.value, code, diagnostics);
            collect_dict_subscripts(&expr.slice, code, diagnostics);
        }
        ast::Expr::Starred(expr) => {
            collect_dict_subscripts(&expr.value, code, diagnostics);
        }
        ast::Expr::List(expr) => {
            for elt in &expr.elts {
                collect_dict_subscripts(elt, code, diagnostics);
            }
        }
        ast::Expr::Tuple(expr) => {
            for elt in &expr.elts {
                collect_dict_subscripts(elt, code, diagnostics);
            }
        }
        ast::Expr::Slice(expr) => {
            if let Some(lower) = &expr.lower {
                collect_dict_subscripts(lower, code, diagnostics);
            }
            if let Some(upper) = &expr.upper {
                collect_dict_subscripts(upper, code, diagnostics);
            }
            if let Some(step) = &expr.step {
                collect_dict_subscripts(step, code, diagnostics);
            }
        }
        ast::Expr::Constant(_) | ast::Expr::Name(_) => {}
    }
}

fn collect_comprehension(
    comprehension: &ast::Comprehension,
    code: &'static str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    collect_dict_subscripts(&comprehension.target, code, diagnostics);
    collect_dict_subscripts(&comprehension.iter, code, diagnostics);
    for if_expr in &comprehension.ifs {
        collect_dict_subscripts(if_expr, code, diagnostics);
    }
}

fn is_typed_dict_base(expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::Name(name) => name.id.as_str() == "TypedDict",
        ast::Expr::Attribute(attr) => attr.attr.as_str() == "TypedDict",
        _ => false,
    }
}

fn is_dict_subscript(expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::Subscript(subscript) => is_dict_base(&subscript.value),
        _ => false,
    }
}

fn is_dict_base(expr: &ast::Expr) -> bool {
    match expr {
        ast::Expr::Name(name) => matches!(name.id.as_str(), "dict" | "Dict"),
        ast::Expr::Attribute(attr) => matches!(attr.attr.as_str(), "dict" | "Dict"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn lint_source(source: &str, config: &RunConfig) -> Vec<String> {
        let path = PathBuf::from("example.py");
        lint_contents(source, &path, config).expect("lint to succeed")
    }

    fn default_config() -> RunConfig {
        build_config(ConfigFile::default()).expect("default config")
    }

    fn config_from_toml(source: &str) -> RunConfig {
        let pyproject: PyProject = toml::from_str(source).expect("parse pyproject");
        let config = pyproject
            .tool
            .and_then(|tool| tool.pydantic_guard)
            .unwrap_or_default();
        build_config(config).expect("build config")
    }

    #[test]
    fn typed_dict_emits_pg001() {
        let source = "from typing import TypedDict\n\nclass User(TypedDict):\n    id: int\n";
        let output = lint_source(source, &default_config());
        assert_eq!(output.len(), 1);
        assert!(output[0].contains("PG001"));
        assert!(output[0].contains("Fix:"));
        assert!(output[0].contains("Example:"));
    }

    #[test]
    fn typed_dict_attribute_emits_pg001() {
        let source = "import typing\n\nclass User(typing.TypedDict):\n    id: int\n";
        let output = lint_source(source, &default_config());
        assert_eq!(output.len(), 1);
        assert!(output[0].contains("PG001"));
    }

    #[test]
    fn dict_annotation_emits_pg002() {
        let source = "from typing import Dict\n\ndata: Dict[str, int]\n";
        let output = lint_source(source, &default_config());
        assert_eq!(output.len(), 1);
        assert!(output[0].contains("PG002"));
    }

    #[test]
    fn typing_dict_annotation_emits_pg002() {
        let source = "import typing\n\ndata: typing.Dict[str, int]\n";
        let output = lint_source(source, &default_config());
        assert_eq!(output.len(), 1);
        assert!(output[0].contains("PG002"));
    }

    #[test]
    fn dict_return_emits_pg003() {
        let source = "def foo() -> dict[str, int]:\n    return {\"a\": 1}\n";
        let output = lint_source(source, &default_config());
        assert_eq!(output.len(), 1);
        assert!(output[0].contains("PG003"));
    }

    #[test]
    fn nested_dict_in_return_emits_pg003() {
        let source = "from typing import Optional\n\ndef foo() -> Optional[dict[str, int]]:\n    return None\n";
        let output = lint_source(source, &default_config());
        assert_eq!(output.len(), 1);
        assert!(output[0].contains("PG003"));
    }

    #[test]
    fn noqa_suppresses_specific_code() {
        let source = "from typing import Dict\n\ndata: Dict[str, int]  # noqa: PG002\n";
        let output = lint_source(source, &default_config());
        assert!(output.is_empty());
    }

    #[test]
    fn skip_paths_for_tests_and_migrations() {
        let config = default_config();
        assert!(config.is_excluded(Path::new("tests/test_model.py")));
        assert!(config.is_excluded(Path::new("src/tests/test_model.py")));
        assert!(config.is_excluded(Path::new("migrations/0001_init.py")));
        assert!(!config.is_excluded(Path::new("src/app/models.py")));
    }

    #[test]
    fn config_can_disable_default_excludes() {
        let config = config_from_toml(
            r#"
[tool.pydantic-guard]
respect-default-excludes = false
"#,
        );
        assert!(!config.is_excluded(Path::new("tests/test_model.py")));
    }

    #[test]
    fn config_can_ignore_rules() {
        let config = config_from_toml(
            r#"
[tool.pydantic-guard]
ignore = ["PG002"]
"#,
        );
        let output = lint_source(
            "from typing import Dict\n\ndata: Dict[str, int]\n",
            &config,
        );
        assert!(output.is_empty());
    }
}
