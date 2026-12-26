use super::*;
use std::collections::BTreeSet;

const WORDS: &str = include_str!("exact.txt");
const FIGURES: &str = include_str!("figures.txt");

const IMPLICIT: &[&str] = &[
    "ZeroDivisionError",
    "IndexError",
    "KeyError",
    "ArithmeticError",
    "LookupError",
    "TypeError",
    "AttributeError",
    "OverflowError",
    "RecursionError",
    "ArithmeticException",
    "ArrayIndexOutOfBoundsException",
    "IndexOutOfBoundsException",
    "StringIndexOutOfBoundsException",
    "NullPointerException",
    "ClassCastException",
    "NumberFormatException",
    "RangeError",
];

const QUIET: &[&str] = &[
    "print",
    "len",
    "str",
    "int",
    "float",
    "slice",
    "trunc",
    "append",
    "upper",
    "lower",
    "strip",
    "join",
    "contains",
    "add",
    "get",
    "startswith",
    "endswith",
    "replace",
    "split",
];

const CHANGERS: &[&str] = &[
    "append", "add", "remove", "insert", "pop", "sort", "reverse", "extend", "clear", "update",
];

fn sentence(key: &str, what: &str) -> String {
    WORDS
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(" = "))
        .unwrap_or(key)
        .replace("@what@", what)
}

pub(super) fn applies(from: Language, to: Language) -> bool {
    let read = matches!(
        from,
        Language::Python | Language::TypeScript | Language::Go | Language::Java
    );
    let written = matches!(
        to,
        Language::Python | Language::TypeScript | Language::Go | Language::Rust
    );
    read && written && from != to
}

fn dynamic(language: Language) -> bool {
    matches!(language, Language::Python | Language::TypeScript)
}

fn truth_words(language: Language) -> (&'static str, &'static str) {
    match language {
        Language::Python => ("True", "False"),
        _ => ("true", "false"),
    }
}

fn nothing_word(language: Language) -> Option<&'static str> {
    match language {
        Language::Python => Some("None"),
        Language::Go => Some("<nil>"),
        Language::Java => Some("null"),
        _ => None,
    }
}

fn root_of(e: &Expr) -> Option<&str> {
    match e {
        Expr::Name(name) => Some(name),
        Expr::Field { of, .. } | Expr::Index { of, .. } => root_of(of),
        _ => None,
    }
}

pub(super) fn cast(out: &Out, ty: &Expr) -> Option<Type> {
    let Expr::Name(name) = ty else {
        return None;
    };
    match (out.source?, name.as_str()) {
        (Language::Java, "int" | "long" | "short") => Some(Type::Int),
        (Language::Java, "double" | "float") => Some(Type::Float),
        _ => None,
    }
}

pub(super) fn numeric(out: &Out, e: &Expr) -> bool {
    out.source.is_some() && matches!(static_type(out, e), Some(Type::Int | Type::Float))
}

pub(super) fn answered(method: &str) -> Option<Type> {
    match method {
        "contains" | "startswith" | "endswith" | "startsWith" | "endsWith" | "HasPrefix"
        | "HasSuffix" => Some(Type::Bool),
        "upper" | "lower" | "strip" | "join" | "replace" | "ReplaceAll" | "repeat" => {
            Some(Type::String)
        }
        "split" | "Split" => Some(Type::List(Box::new(Type::String))),
        _ => None,
    }
}

pub(super) fn borrowed(out: &Out, value: &Expr) -> bool {
    out.source.is_some() && matches!(value, Expr::Str(_))
}

pub(super) fn fixed_text(out: &Out, name: &str) -> bool {
    let text = out.constant_types.get(name) == Some(&Type::String);
    out.source.is_some() && text && !out.binding_types.contains_key(name)
}

pub(super) fn learned(method: &str) -> Option<Type> {
    match method {
        "Contains" | "equals" | "isEmpty" => Some(Type::Bool),
        "Repeat" | "ToUpper" | "ToLower" | "TrimSpace" | "charAt" | "substring" => {
            Some(Type::String)
        }
        "letters" => Some(Type::List(Box::new(Type::String))),
        "indexOf" => Some(Type::Int),
        _ => None,
    }
}

fn renamed<'a>(
    from: Language,
    of: &'a Expr,
    name: &'a str,
    args: &'a [Expr],
) -> (&'a Expr, &'a str, &'a [Expr]) {
    let library = matches!(of, Expr::Name(module) if module == "strings");
    let script = matches!(from, Language::TypeScript | Language::Java);
    match (name, args) {
        ("Split", [text, rest @ ..]) if library => (text, "split", rest),
        ("HasPrefix", [text, rest @ ..]) if library => (text, "startswith", rest),
        ("Repeat", [text, rest @ ..]) if library => (text, "repeat", rest),
        ("HasSuffix", [text, rest @ ..]) if library => (text, "endswith", rest),
        ("ReplaceAll", [text, rest @ ..]) if library => (text, "replace", rest),
        ("startsWith", _) if script => (of, "startswith", args),
        ("endsWith", _) if script => (of, "endswith", args),
        ("getOrDefault", _) if from == Language::Java => (of, "get", args),
        _ => (of, name, args),
    }
}

fn spelling(out: &Out, from: Language, of: &Expr, name: &str, count: usize) -> Option<String> {
    let kind = static_type(out, of);
    let text = kind == Some(Type::String);
    let to = out.language;
    let named = matches!(of, Expr::Name(_));
    if let (Some(Type::Map(key, _)), Language::Rust, true) = (&kind, to, named) {
        let borrow = match **key {
            Type::String => "&*",
            _ => "&",
        };
        match (name, count) {
            ("get", 2) => {
                return Some(format!("@of@.get({borrow}@0@).cloned().unwrap_or(@1@)"));
            }
            ("contains", 1) => return Some(format!("@of@.contains_key({borrow}@0@)")),
            _ => {}
        }
    }
    if let (Some(Type::List(item)), "contains", 1, true) = (&kind, name, count, named) {
        let scalar = matches!(**item, Type::Int | Type::Float | Type::Bool);
        let found = match (to, from == Language::Python) {
            (Language::Go, true) => Some("slices.Contains(@of@, @0@)"),
            (Language::Rust, true) if scalar => Some("@of@.contains(&@0@)"),
            (Language::Rust, true) if **item == Type::String => {
                Some("@of@.iter().any(|item| *item == *@0@)")
            }
            _ => None,
        };
        if let Some(found) = found {
            return Some(found.to_string());
        }
    }
    if from == Language::Java && to == Language::TypeScript && text {
        let found = match (name, count) {
            ("charAt", 1) => Some("@of@.charAt(@0@)"),
            ("indexOf", 1) => Some("@of@.indexOf(@0@)"),
            ("substring", 1) => Some("@of@.substring(@0@)"),
            ("substring", 2) => Some("@of@.substring(@0@, @1@)"),
            ("equals", 1) => Some("(@of@ === @0@)"),
            ("isEmpty", 0) => Some("(@of@.length === 0)"),
            _ => None,
        };
        if let Some(found) = found {
            return Some(found.to_string());
        }
    }
    let held = match kind {
        Some(Type::Map(_, value)) if named => Some(*value),
        _ => None,
    };
    let item = match static_type(out, of) {
        Some(Type::List(item)) if matches!(of, Expr::Name(_)) && from == Language::Python => {
            Some(*item)
        }
        _ => None,
    };
    let turned = match (name, count, item) {
        ("sort", 0, Some(item)) => {
            let item = sortable(to, &item)?;
            figured(&ordering(to, &item, "sort"), &item)
        }
        ("reverse", 0, Some(_)) => figured(&format!("reverse.{}", suffix(to)?), &Type::Int),
        _ => None,
    };
    if let Some(turned) = turned {
        return Some(turned.to_string());
    }
    let found = match (name, count) {
        ("startswith", 1) if text => match to {
            Language::Python => "@of@.startswith(@0@)",
            Language::TypeScript => "@of@.startsWith(@0@)",
            Language::Go => "strings.HasPrefix(@of@, @0@)",
            Language::Rust => "@of@.starts_with(&*@0@)",
            _ => return None,
        },
        ("endswith", 1) if text => match to {
            Language::Python => "@of@.endswith(@0@)",
            Language::TypeScript => "@of@.endsWith(@0@)",
            Language::Go => "strings.HasSuffix(@of@, @0@)",
            Language::Rust => "@of@.ends_with(&*@0@)",
            _ => return None,
        },
        ("replace", 2) if text && from != Language::TypeScript => match to {
            Language::Python => "@of@.replace(@0@, @1@)",
            Language::TypeScript => "@of@.replaceAll(@0@, @1@)",
            Language::Go => "strings.ReplaceAll(@of@, @0@, @1@)",
            Language::Rust => "@of@.replace(&*@0@, &*@1@)",
            _ => return None,
        },
        ("letters", 0) if text && from == Language::Python => match to {
            Language::TypeScript => "[...@of@]",
            Language::Go => "strings.Split(@of@, \"\")",
            Language::Rust => "@of@.chars().map(|c| c.to_string()).collect::<Vec<String>>()",
            _ => return None,
        },
        ("repeat", 1) if text && matches!(from, Language::Python | Language::Go) => match to {
            Language::Python => "@of@ * @0@",
            Language::TypeScript => "@of@.repeat(@0@)",
            Language::Go => "strings.Repeat(@of@, @0@)",
            Language::Rust => "@of@.repeat(@0@)",
            _ => return None,
        },
        ("split", 1) if text && from != Language::Java => match to {
            Language::Python | Language::TypeScript => "@of@.split(@0@)",
            Language::Go => "strings.Split(@of@, @0@)",
            Language::Rust => include_str!("split_rust.txt").trim_end(),
            _ => return None,
        },
        ("get", 2) => match (to, held.and_then(stated)?) {
            (Language::Python, _) => "@of@.get(@0@, @1@)",
            (Language::TypeScript, _) => "(@of@[@0@] ?? @1@)",
            (Language::Go, value) => {
                let lookup = include_str!("get_go.txt").trim_end();
                return Some(lookup.replace("@type@", &go_type(&value)));
            }
            _ => return None,
        },
        ("contains", 1) if held.is_some() => match to {
            Language::TypeScript => "Object.hasOwn(@of@, @0@)",
            Language::Go => "func() bool { _, ok := @of@[@0@]; return ok }()",
            _ => return None,
        },
        _ => return None,
    };
    Some(found.to_string())
}

fn suffix(language: Language) -> Option<&'static str> {
    match language {
        Language::Python => Some("py"),
        Language::TypeScript => Some("ts"),
        Language::Go => Some("go"),
        Language::Rust => Some("rs"),
        _ => None,
    }
}

fn figured(key: &str, kind: &Type) -> Option<&'static str> {
    let precise = match kind {
        Type::Float => format!("{key}.float"),
        _ => format!("{key}.whole"),
    };
    let find = |key: &str| {
        FIGURES
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(" = "))
    };
    find(&precise).or_else(|| find(key))
}

fn sortable(to: Language, item: &Type) -> Option<Type> {
    match item {
        Type::Int | Type::Float => Some(item.clone()),
        Type::String => Some(Type::String),
        _ => None,
    }
    .filter(|_| suffix(to).is_some())
}

fn ordering(to: Language, item: &Type, word: &str) -> String {
    match (to, item) {
        (Language::TypeScript, Type::String) => format!("{word}text.ts"),
        _ => format!("{word}.{}", suffix(to).unwrap_or_default()),
    }
}

fn typed(out: &Out, text: &str, kind: &Type) -> String {
    let spell = |kind: &Type| match out.language {
        Language::Go => go_type(kind),
        _ => rust_type(kind),
    };
    text.replace("@type@", &spell(kind))
        .replace("@whole@", &spell(&Type::Int))
}

fn figure(out: &Out, from: Language, name: &str, args: &[Expr]) -> Option<(String, Type)> {
    if shadows_builtin(out, name) || out.functions.contains_key(name) {
        return None;
    }
    let kinds: Vec<Option<Type>> = args.iter().map(|arg| static_type(out, arg)).collect();
    let to = suffix(out.language)?;
    let found = |word: &str, kind: &Type| {
        figured(&format!("{word}.{to}"), kind).map(|text| typed(out, text, kind))
    };
    if from == Language::Go {
        return match (name, kinds.as_slice()) {
            ("len", [Some(Type::String)]) => Some((found("bytes", &Type::Int)?, Type::Int)),
            _ => None,
        };
    }
    if from != Language::Python {
        return None;
    }
    match (name, args, kinds.as_slice()) {
        ("round", _, [Some(Type::Float)]) => {
            return Some((found("round", &Type::Int)?, Type::Int));
        }
        ("slice", [Expr::Name(_), _, _], [Some(Type::List(item)), _, _]) => {
            return Some((found("slice", item)?, Type::List(item.clone())));
        }
        ("slice", [Expr::Name(_), _, _], [Some(Type::String), _, _]) => {
            return Some((found("slicetext", &Type::Int)?, Type::String));
        }
        _ => {}
    }
    let number = |kind: &Type| matches!(kind, Type::Int | Type::Float);
    let listed = match (args, kinds.as_slice()) {
        ([Expr::Name(_)], [Some(Type::List(item))]) if number(item) => Some((**item).clone()),
        _ => None,
    };
    let ordered = match (args, kinds.as_slice()) {
        ([Expr::Name(_)], [Some(Type::List(item))]) => sortable(out.language, item),
        _ => None,
    };
    if name == "sorted" {
        let item = ordered?;
        let text = figured(&ordering(out.language, &item, "sorted"), &item)?;
        let spelled = match out.language {
            Language::Go => go_type(&item),
            _ => rust_type(&item),
        };
        return Some((text.replace("@type@", &spelled), Type::List(Box::new(item))));
    }
    let (word, kind) = match (name, kinds.as_slice()) {
        ("sum", [_]) => ("sum", listed.filter(|item| *item == Type::Int)?),
        ("min", [_]) => ("least", listed?),
        ("max", [_]) => ("most", listed?),
        ("min", [Some(left), Some(right)]) if left == right && number(left) => {
            ("lesser", left.clone())
        }
        ("max", [Some(left), Some(right)]) if left == right && number(left) => {
            ("greater", left.clone())
        }
        ("abs", [Some(kind)]) if number(kind) => ("size", kind.clone()),
        _ => return None,
    };
    let to = out.language;
    let text = figured(&format!("{word}.{}", suffix(to)?), &kind)?;
    let spelled = match to {
        Language::Go => go_type(&kind),
        _ => rust_type(&kind),
    };
    Some((text.replace("@type@", &spelled), kind))
}

pub(super) fn figures(out: &Out, name: &str, args: &[Expr]) -> Option<Type> {
    figure(out, out.source?, name, args).map(|(_, kind)| kind)
}

fn counted_back(index: &Expr) -> Option<String> {
    let digits = match index {
        Expr::Unary {
            op: UnaryOp::Neg,
            operand,
        } => match operand.as_ref() {
            Expr::Int(text) => text.clone(),
            _ => return None,
        },
        Expr::Int(text) => text.strip_prefix('-')?.to_string(),
        _ => return None,
    };
    digits.chars().all(|c| c.is_ascii_digit()).then_some(digits)
}

fn ended(out: &Out, from: Language, of: &Expr, index: &Expr) -> Option<String> {
    let listed = matches!(static_type(out, of), Some(Type::List(_)));
    if from != Language::Python || !listed || !matches!(of, Expr::Name(_)) {
        return None;
    }
    let text = figured(&format!("end.{}", suffix(out.language)?), &Type::Int)?;
    Some(text.replace("@n@", &counted_back(index)?))
}

fn lettered(out: &Out, from: Language, of: &Expr, index: &Expr) -> Option<String> {
    let text = static_type(out, of) == Some(Type::String);
    if from != Language::Python || !text || !matches!(of, Expr::Name(_)) {
        return None;
    }
    let to = suffix(out.language)?;
    match counted_back(index) {
        Some(n) => Some(figured(&format!("last.{to}"), &Type::Int)?.replace("@n@", &n)),
        None => {
            let whole = static_type(out, index) == Some(Type::Int);
            let found = figured(&format!("letter.{to}"), &Type::Int)?;
            whole.then(|| found.to_string())
        }
    }
}

pub(super) fn from_end(
    out: &mut Out,
    of: &Expr,
    index: &Expr,
    render: fn(&mut Out, &Expr) -> String,
) -> Option<String> {
    let from = out.source?;
    let text = ended(out, from, of, index).or_else(|| lettered(out, from, of, index))?;
    let at = match text.contains("@i@") {
        true => render(out, index),
        false => String::new(),
    };
    Some(text.replace("@of@", &render(out, of)).replace("@i@", &at))
}

fn options(from: Language, args: &[Expr]) -> Option<(String, String, Vec<&Expr>)> {
    if from != Language::Python {
        return None;
    }
    let (mut sep, mut end) = (" ".to_string(), "\n".to_string());
    let mut shown = Vec::new();
    let mut named = false;
    for arg in args {
        match arg {
            Expr::Keyword { name, value } => {
                let Expr::Str(text) = value.as_ref() else {
                    return None;
                };
                match name.as_str() {
                    "sep" => sep = text.clone(),
                    "end" => end = text.clone(),
                    _ => return None,
                }
                named = true;
            }
            other => shown.push(other),
        }
    }
    named.then_some((sep, end, shown))
}

fn printing(
    out: &mut Out,
    from: Language,
    args: &[Expr],
    render: fn(&mut Out, &Expr) -> String,
) -> Option<String> {
    let (sep, end, items) = options(from, args)?;
    let to = suffix(out.language)?;
    let word = match items.is_empty() {
        true => "printend",
        false => "print",
    };
    let whole = figured(&format!("{word}.{to}"), &Type::Int)?;
    let each = figured(&format!("printed.{to}"), &Type::Int)?;
    let mut written = Vec::new();
    for item in items {
        let rendered = render(out, item);
        let text = shown(out, item, rendered);
        written.push(each.replace("@item@", &text));
    }
    if out.language == Language::Go {
        out.go_imports.insert("fmt");
        if !written.is_empty() {
            out.go_imports.insert("strings");
        }
    }
    let language = out.language;
    Some(
        whole
            .replace("@items@", &written.join(", "))
            .replace("@sep@", &quoted(language, &sep))
            .replace("@end@", &quoted(language, &end)),
    )
}

fn once(side: &Expr) -> bool {
    matches!(side, Expr::Name(_) | Expr::Int(_) | Expr::Str(_))
}

fn formed<'a>(out: &Out, from: Language, e: &'a Expr) -> Option<(String, Type, [&'a Expr; 2])> {
    if from != Language::Python {
        return None;
    }
    let Expr::Binary { op, left, right } = e else {
        return None;
    };
    let to = suffix(out.language)?;
    let found = |word: &str, kind: &Type| {
        figured(&format!("{word}.{to}"), kind).map(|text| typed(out, text, kind))
    };
    let sides = [left.as_ref(), right.as_ref()];
    if matches!(op, BinaryOp::Mul) {
        let (Expr::ListLit(items), Expr::Int(count)) = (left.as_ref(), right.as_ref()) else {
            return None;
        };
        let [item] = items.as_slice() else {
            return None;
        };
        let kind = match item {
            Expr::Int(_) => Type::Int,
            Expr::Float(_) => Type::Float,
            Expr::Bool(_) => Type::Bool,
            _ => return None,
        };
        if !count.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let text = found("filled", &kind)?;
        return Some((text, Type::List(Box::new(kind)), [item, right.as_ref()]));
    }
    let (l, r) = (static_type(out, left), static_type(out, right));
    let fraction = number(l.clone(), r.clone()) == Some(Type::Float);
    let both = match (l, r) {
        (Some(l), Some(r)) if l == r => Some(l),
        _ => None,
    };
    let simple = |item: &Type| matches!(item, Type::Int | Type::String | Type::Bool);
    let (text, kind) = match (op, both) {
        (BinaryOp::FloorDiv, _) if fraction => (found("floatdiv", &Type::Int)?, Type::Float),
        (BinaryOp::FloorRem, _) if fraction => (found("floatrem", &Type::Int)?, Type::Float),
        (BinaryOp::Add, Some(Type::List(item))) => (found("joined", &Type::Int)?, Type::List(item)),
        (BinaryOp::Add, Some(Type::String)) => (found("text", &Type::Int)?, Type::String),
        (BinaryOp::Eq, Some(Type::List(item))) if simple(&item) => {
            (found("same", &Type::Int)?, Type::Bool)
        }
        (BinaryOp::Ne, Some(Type::List(item))) if simple(&item) => {
            (found("differ", &Type::Int)?, Type::Bool)
        }
        (BinaryOp::Or, Some(Type::Int)) if once(left) => {
            (found("eithernumber", &Type::Int)?, Type::Int)
        }
        (BinaryOp::Or, Some(Type::String)) if once(left) => {
            (found("eithertext", &Type::Int)?, Type::String)
        }
        (BinaryOp::And, Some(Type::Int)) if once(left) => {
            (found("bothnumber", &Type::Int)?, Type::Int)
        }
        (BinaryOp::And, Some(Type::String)) if once(left) => {
            (found("bothtext", &Type::Int)?, Type::String)
        }
        _ => return None,
    };
    Some((text, kind, sides))
}

pub(super) fn filled(out: &Out, e: &Expr) -> Option<Type> {
    formed(out, out.source?, e).map(|(_, kind, _)| kind)
}

pub(super) fn binary(
    out: &mut Out,
    e: &Expr,
    render: fn(&mut Out, &Expr) -> String,
) -> Option<String> {
    let (mut text, _, sides) = formed(out, out.source?, e)?;
    for import in ["slices", "math"] {
        if text.contains(&format!("{import}.")) {
            out.go_imports.insert(import);
        }
    }
    for (at, side) in sides.iter().enumerate() {
        text = text.replace(&format!("@{at}@"), &render(out, side));
    }
    Some(text)
}

pub(super) fn method_call(
    out: &mut Out,
    callee: &Expr,
    args: &[Expr],
    render: fn(&mut Out, &Expr) -> String,
) -> Option<String> {
    let from = out.source?;
    if let Expr::Name(name) = callee {
        if name == "print" && !shadows_builtin(out, name) {
            return printing(out, from, args, render);
        }
        let (mut text, _) = figure(out, from, name, args)?;
        for import in ["slices", "math"] {
            if text.contains(&format!("{import}.")) {
                out.go_imports.insert(import);
            }
        }
        for (at, arg) in args.iter().enumerate() {
            text = text.replace(&format!("@{at}@"), &render(out, arg));
        }
        return Some(text);
    }
    let Expr::Field { of, name } = callee else {
        return None;
    };
    let (of, name, args) = renamed(from, of, name, args);
    let mut text = spelling(out, from, of, name, args.len())?;
    for import in ["strings", "slices"] {
        if text.contains(&format!("{import}.")) {
            out.go_imports.insert(import);
        }
    }
    text = text.replace("@of@", &receiver(render(out, of), of));
    for (at, arg) in args.iter().enumerate() {
        text = text.replace(&format!("@{at}@"), &render(out, arg));
    }
    Some(text)
}

fn constant(e: &Expr) -> bool {
    match e {
        Expr::Int(_) | Expr::Float(_) => true,
        Expr::Unary {
            op: UnaryOp::Neg,
            operand,
        } => constant(operand),
        Expr::Binary { left, right, .. } => constant(left) && constant(right),
        _ => false,
    }
}

fn fractional(e: &Expr) -> bool {
    match e {
        Expr::Float(_) => true,
        Expr::Unary { operand, .. } => fractional(operand),
        Expr::Binary { left, right, .. } => fractional(left) || fractional(right),
        _ => false,
    }
}

pub(super) fn fixed(out: &Out, e: &Expr) -> bool {
    out.source.is_some() && constant(e) && fractional(e)
}

pub(super) fn folds(out: &Out, left: &Expr, right: &Expr) -> bool {
    let both = constant(left) && constant(right);
    out.source.is_some() && both && (fractional(left) || fractional(right))
}

fn stated(ty: Type) -> Option<Type> {
    Some(ty).filter(|ty| !matches!(ty, Type::Named { name, .. } if name.is_empty()))
}

fn gathered(out: &mut Out, value: &Expr) -> Option<Type> {
    let Expr::Comprehension {
        element,
        binding,
        iterable,
        ..
    } = value
    else {
        return static_type(out, value);
    };
    let Some(Type::List(item)) = static_type(out, iterable) else {
        return None;
    };
    let before = out.binding_types.insert(binding.clone(), *item);
    let made = static_type(out, element);
    match before {
        Some(before) => out.binding_types.insert(binding.clone(), before),
        None => out.binding_types.remove(binding),
    };
    made.map(|made| Type::List(Box::new(made)))
}

pub(super) fn settle(f: &Function, out: &mut Out) {
    if out.source.is_none() {
        return;
    }
    for _ in 0..2 {
        each_stmt(&f.body, &mut |stmt| {
            let mut learned: Vec<(&String, Type)> = Vec::new();
            match stmt {
                Stmt::TupleAssign { names, value, .. } => {
                    if let Some(Type::Tuple(parts)) = static_type(out, value) {
                        if parts.len() == names.len() {
                            learned.extend(names.iter().zip(parts));
                        }
                    }
                }
                Stmt::ForEach {
                    binding, iterable, ..
                } => match static_type(out, iterable) {
                    Some(Type::List(inner) | Type::Set(inner)) => learned.push((binding, *inner)),
                    Some(Type::String) => learned.push((binding, Type::String)),
                    _ => {}
                },
                Stmt::ForEachIndexed {
                    index,
                    binding,
                    iterable,
                    ..
                } => match static_type(out, iterable) {
                    Some(Type::List(inner)) => {
                        learned.push((index, Type::Int));
                        learned.push((binding, *inner));
                    }
                    Some(Type::Map(key, value)) => {
                        learned.push((index, *key));
                        learned.push((binding, *value));
                    }
                    _ => {}
                },
                Stmt::Let {
                    name,
                    ty: None,
                    value: Some(value),
                    ..
                } => learned.extend(gathered(out, value).map(|ty| (name, ty))),
                _ => {}
            }
            for (name, ty) in learned {
                if let Some(ty) = stated(ty) {
                    out.binding_types.entry(name.clone()).or_insert(ty);
                }
            }
        });
    }
}

fn raises(out: &Out, body: &[Stmt]) -> bool {
    fn calls(out: &Out, e: &Expr) -> bool {
        match e {
            Expr::Call { callee, args } | Expr::New { callee, args } => {
                let known = match callee.as_ref() {
                    Expr::Name(name) if out.functions.contains_key(name) => {
                        out.throwing.contains(name)
                    }
                    Expr::Name(name) => !QUIET.contains(&name.as_str()),
                    Expr::Field { name, .. } => !QUIET.contains(&name.as_str()),
                    _ => true,
                };
                known || args.iter().any(|arg| calls(out, arg))
            }
            Expr::Binary { left, right, .. } => calls(out, left) || calls(out, right),
            Expr::Unary { operand, .. } | Expr::Await(operand) | Expr::Propagate(operand) => {
                calls(out, operand)
            }
            Expr::Index { of, index } => calls(out, of) || calls(out, index),
            Expr::Field { of, .. } => calls(out, of),
            Expr::Template(parts) => parts.iter().any(|part| match part {
                TemplatePart::Expr(inner) => calls(out, inner),
                TemplatePart::Text(_) => false,
            }),
            Expr::Keyword { value, .. } => calls(out, value),
            _ => false,
        }
    }
    let mut found = false;
    each_stmt(body, &mut |stmt| {
        found |= match stmt {
            Stmt::Throw(_) | Stmt::Try { .. } => true,
            Stmt::Expr(e) | Stmt::Return(Some(e)) => calls(out, e),
            Stmt::Let { value: Some(e), .. } | Stmt::Assign { value: e, .. } => calls(out, e),
            Stmt::If { condition, .. } | Stmt::While { condition, .. } => calls(out, condition),
            Stmt::TupleAssign { value, .. } => calls(out, value),
            Stmt::ForEach { iterable, .. } | Stmt::ForEachIndexed { iterable, .. } => {
                calls(out, iterable)
            }
            _ => false,
        };
    });
    found
}

pub(super) fn number(left: Option<Type>, right: Option<Type>) -> Option<Type> {
    match (left?, right?) {
        (left, right) if left == right => Some(left),
        (Type::Int, Type::Float) | (Type::Float, Type::Int) => Some(Type::Float),
        _ => None,
    }
}

pub(super) fn more(out: &Out, e: &Expr) -> Option<Type> {
    match e {
        Expr::Binary {
            op:
                BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge,
            ..
        } => Some(Type::Bool),
        Expr::Binary {
            op: BinaryOp::And | BinaryOp::Or,
            left,
            right,
        } => {
            let (left, right) = (static_type(out, left)?, static_type(out, right)?);
            let chosen =
                matches!(left, Type::Int | Type::String) && out.source.is_some_and(dynamic);
            (left == right && (left == Type::Bool || chosen)).then_some(left)
        }
        Expr::Binary {
            op: BinaryOp::TrueDiv,
            ..
        } => Some(Type::Float),
        Expr::Unary {
            op: UnaryOp::Not, ..
        }
        | Expr::InstanceOf { .. } => Some(Type::Bool),
        Expr::Template(_) => Some(Type::String),
        Expr::Index { of, .. } => match static_type(out, of)? {
            Type::List(inner) => Some(*inner),
            Type::Map(_, value) => Some(*value),
            Type::String => Some(Type::String),
            _ => None,
        }
        .filter(|ty| !matches!(ty, Type::Named { name, .. } if name.is_empty())),
        Expr::Field { of, name } => match (static_type(out, of), of.as_ref()) {
            (Some(Type::Named { name: record, .. }), _) => out
                .record_field_types
                .get(&record)
                .and_then(|fields| fields.get(name).cloned())
                .or_else(|| {
                    let defaults = out.record_field_defaults.get(&record)?;
                    let (_, value) = defaults.iter().find(|(field, _)| field == name)?;
                    literal_type_of(value)
                }),
            (None, Expr::Name(word))
                if out.names.get(word).map(String::as_str) == Some(receiver_word(out.language)) =>
            {
                out.field_types.get(name).cloned()
            }
            _ => None,
        },
        Expr::Ternary {
            then, otherwise, ..
        } => {
            let then = static_type(out, then)?;
            (Some(&then) == static_type(out, otherwise).as_ref()).then_some(then)
        }
        Expr::RecordLit { ty, .. } => Some(Type::named(ty.clone())),
        Expr::Cast { ty, .. } => cast(out, ty),
        Expr::ListLit(items) => {
            let inner = items.first().and_then(|first| static_type(out, first));
            Some(Type::List(Box::new(
                inner.unwrap_or_else(|| Type::named("")),
            )))
        }
        _ => None,
    }
}

fn truth(out: &Out, from: Language, rendered: &str) -> Option<String> {
    let (yes, no) = truth_words(from);
    if truth_words(out.language) == (yes, no) {
        return None;
    }
    Some(match out.language {
        Language::Python => format!("(\"{yes}\" if {rendered} else \"{no}\")"),
        Language::Go => format!("map[bool]string{{true: \"{yes}\", false: \"{no}\"}}[{rendered}]"),
        Language::Rust => format!("(if {rendered} {{ \"{yes}\" }} else {{ \"{no}\" }})"),
        _ => format!("({rendered} ? \"{yes}\" : \"{no}\")"),
    })
}

pub(super) fn worded(out: &Out, arg: &Expr) -> bool {
    plain(out, arg, "").is_some()
}

pub(super) fn plain(out: &Out, arg: &Expr, rendered: &str) -> Option<String> {
    let from = out.source?;
    if matches!(arg, Expr::Null) {
        return Some(quoted(out.language, nothing_word(from)?));
    }
    if static_type(out, arg) != Some(Type::Bool) {
        return None;
    }
    truth(out, from, rendered)
}

pub(super) fn as_text(out: &mut Out, arg: &Expr, rendered: &str) -> Option<String> {
    let from = out.source?;
    match static_type(out, arg)? {
        Type::Bool => {
            let words = truth(out, from, rendered)?;
            Some(match out.language {
                Language::Rust => format!("{words}.to_string()"),
                _ => words,
            })
        }
        Type::Float => {
            out.float_style?;
            let name = float_text::name(out.language)?;
            out.float_shown = true;
            if out.language == Language::Go {
                out.go_imports.extend(["math", "strconv", "strings"]);
            }
            Some(match out.language {
                Language::Python => format!("str({name}({rendered}))"),
                _ => format!("{name}({rendered})"),
            })
        }
        _ => None,
    }
}

struct Audit<'a> {
    out: &'a mut Out,
    from: Language,
    bound: BTreeSet<String>,
    params: BTreeSet<String>,
    caught: Vec<String>,
    found: BTreeSet<String>,
}

fn names_of(f: &Function, into: &mut BTreeSet<String>) {
    into.extend(f.params.iter().map(|p| p.name.clone()));
    bound_names(&f.body, into);
}

fn explicit(out: &Out, e: &mut Expr) {
    match e {
        Expr::Binary {
            op: BinaryOp::And | BinaryOp::Or,
            left,
            right,
        } => {
            explicit(out, left);
            explicit(out, right);
        }
        Expr::Unary {
            op: UnaryOp::Not,
            operand,
        } => explicit(out, operand),
        _ => {
            let kind = static_type(out, e);
            let empty = match kind {
                Some(Type::Int | Type::List(_)) => Expr::Int("0".to_string()),
                Some(Type::Float) => Expr::Float("0.0".to_string()),
                Some(Type::String) => Expr::Str(String::new()),
                _ => return,
            };
            let held = std::mem::replace(e, Expr::Null);
            let subject = match kind {
                Some(Type::List(_)) => Expr::Call {
                    callee: Box::new(Expr::Name("len".to_string())),
                    args: vec![held],
                },
                _ => held,
            };
            *e = Expr::Binary {
                op: BinaryOp::Ne,
                left: Box::new(subject),
                right: Box::new(empty),
            };
        }
    }
}

fn repeated(out: &Out, e: &mut Expr) {
    for inner in subexpressions_mut(e) {
        repeated(out, inner);
    }
    let counted =
        |count: &Expr| matches!(count, Expr::Int(n) if n.chars().all(|c| c.is_ascii_digit()));
    let text = |side: &Expr| static_type(out, side) == Some(Type::String);
    let made = match &*e {
        Expr::Binary {
            op: BinaryOp::Mul,
            left,
            right,
        } => {
            let sides = match (text(left) && counted(right), counted(left) && text(right)) {
                (true, _) => Some((left, right)),
                (_, true) => Some((right, left)),
                _ => None,
            };
            sides.map(|(of, count)| Expr::Call {
                callee: Box::new(Expr::Field {
                    of: of.clone(),
                    name: "repeat".to_string(),
                }),
                args: vec![(**count).clone()],
            })
        }
        _ => None,
    };
    if let Some(made) = made {
        *e = made;
    }
}

fn conditions(out: &Out, body: &mut [Stmt]) {
    for stmt in body.iter_mut() {
        if let Stmt::If { condition, .. } | Stmt::While { condition, .. } = stmt {
            explicit(out, condition);
        }
        if let Stmt::ForEach { iterable, .. } = stmt {
            let text = static_type(out, iterable) == Some(Type::String);
            if text && !out.methods.contains("letters") {
                let held = std::mem::replace(iterable, Expr::Null);
                *iterable = Expr::Call {
                    callee: Box::new(Expr::Field {
                        of: Box::new(held),
                        name: "letters".to_string(),
                    }),
                    args: Vec::new(),
                };
            }
        }
        for e in statement_expressions_mut(stmt) {
            repeated(out, e);
        }
        for inner in sub_bodies_mut(stmt) {
            conditions(out, inner);
        }
    }
}

fn truthful(out: &mut Out, f: &mut Function) {
    let kept = out.binding_types.clone();
    let scope = out.enter_method(f);
    out.binding_types = declared_bindings(f);
    settle_list_element_types(f, out);
    settle_set_element_types(f, out);
    settle_inferred_bindings(f, out);
    let returns = out.function_returns.clone();
    settle_call_bindings(f, &returns, &mut out.binding_types);
    settle(f, out);
    conditions(out, &mut f.body);
    out.leave_method(scope);
    out.binding_types = kept;
}

pub(super) fn truths(out: &mut Out, module: &Module) -> Option<Module> {
    if out.source != Some(Language::Python) || shadows_builtin(out, "len") {
        return None;
    }
    let mut module = module.clone();
    for item in &mut module.items {
        match item {
            Item::Function(f) => truthful(out, f),
            Item::Record(r) => r.methods.iter_mut().for_each(|m| truthful(out, m)),
            _ => {}
        }
    }
    Some(module)
}

pub(super) fn audit(out: &mut Out, module: &Module) {
    let Some(from) = out.source else {
        return;
    };
    let mut bound = BTreeSet::new();
    for item in &module.items {
        match item {
            Item::Function(f) => names_of(f, &mut bound),
            Item::Record(r) => r.methods.iter().for_each(|m| names_of(m, &mut bound)),
            Item::Statement(stmt) => bound_names(std::slice::from_ref(stmt), &mut bound),
            Item::Test { body, .. } => bound_names(body, &mut bound),
            Item::Constant(c) => {
                bound.insert(c.name.clone());
            }
            Item::Import {
                target: Some(target),
                ..
            } if target.resolved.is_some() => {
                for name in &target.names {
                    bound.insert(name.alias.clone().unwrap_or_else(|| name.name.clone()));
                }
            }
            _ => {}
        }
    }
    let mut audit = Audit {
        out,
        from,
        bound,
        params: BTreeSet::new(),
        caught: Vec::new(),
        found: BTreeSet::new(),
    };
    for item in &module.items {
        match item {
            Item::Function(f) => audit.function(f),
            Item::Record(r) => r.methods.iter().for_each(|m| audit.function(m)),
            Item::Constant(c) => {
                let text = static_type(audit.out, &c.value) == Some(Type::String);
                let literal = matches!(c.value, Expr::Str(_));
                if text && !literal && audit.out.language == Language::Rust {
                    audit.flag("text-constant", &c.name);
                }
                audit.expr(&c.value);
            }
            Item::Statement(stmt) => {
                audit.out.binding_types.clear();
                audit.stmt(stmt);
            }
            Item::Test { body, .. } => audit.block(body),
            _ => {}
        }
    }
    let Audit { out, found, .. } = audit;
    out.binding_types.clear();
    for text in found {
        out.fidelity.unchecked_forms += 1;
        out.fidelity.notes.push(text);
    }
}

impl Audit<'_> {
    fn flag(&mut self, key: &str, what: &str) {
        self.found.insert(sentence(key, what));
    }

    fn kind(&self, e: &Expr) -> Option<Type> {
        static_type(self.out, e)
    }

    fn is_caught(&self, e: &Expr) -> bool {
        matches!(e, Expr::Name(name) if self.caught.contains(name))
    }

    fn is_record(&self, kind: &Option<Type>) -> bool {
        matches!(kind, Some(Type::Named { name, .. }) if self.out.records.contains_key(name))
    }

    fn function(&mut self, f: &Function) {
        let kept = self.out.binding_types.clone();
        let scope = self.out.enter_method(f);
        self.out.binding_types = declared_bindings(f);
        settle_list_element_types(f, self.out);
        settle_set_element_types(f, self.out);
        settle_inferred_bindings(f, self.out);
        let returns = self.out.function_returns.clone();
        settle_call_bindings(f, &returns, &mut self.out.binding_types);
        settle(f, self.out);
        let params = f
            .params
            .iter()
            .map(|p| p.name.clone())
            .filter(|name| Some(name) != f.receiver_binding.as_ref())
            .collect();
        let outer = std::mem::replace(&mut self.params, params);
        for p in &f.params {
            if let Some(default) = &p.default {
                self.expr(default);
            }
        }
        self.block(&f.body);
        self.params = outer;
        self.out.leave_method(scope);
        self.out.binding_types = kept;
    }

    fn block(&mut self, body: &[Stmt]) {
        for stmt in body {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Return(Some(e)) | Stmt::Expr(e) | Stmt::Throw(e) => self.expr(e),
            Stmt::Let {
                value: Some(value), ..
            } => {
                self.shared(value);
                self.expr(value);
            }
            Stmt::Assign { target, value } => {
                self.changed(target);
                self.shared(value);
                self.expr(target);
                self.expr(value);
            }
            Stmt::TupleAssign { value, .. } => self.expr(value),
            Stmt::If { condition, .. } | Stmt::While { condition, .. } => {
                self.truth(condition);
                self.expr(condition);
            }
            Stmt::IfPresent { value, .. } | Stmt::WhilePresent { value, .. } => self.expr(value),
            Stmt::CountedFor {
                init,
                condition,
                update,
                ..
            } => {
                if let Some(init) = init {
                    self.stmt(init);
                }
                if let Some(condition) = condition {
                    self.expr(condition);
                }
                if let Some(update) = update {
                    self.stmt(update);
                }
            }
            Stmt::ForEach { iterable, .. } | Stmt::ForEachIndexed { iterable, .. } => {
                self.walked(iterable);
                self.expr(iterable);
            }
            Stmt::Switch { subject, arms, .. } => {
                self.expr(subject);
                for (values, _) in arms {
                    for value in values {
                        self.expr(value);
                    }
                }
            }
            Stmt::MatchVariants { subject, .. } => self.expr(subject),
            Stmt::Assert { condition, message } => {
                self.expr(condition);
                if let Some(message) = message {
                    self.expr(message);
                }
            }
            Stmt::LocalFunction(f) => self.function(f),
            Stmt::BreakWith {
                value: Some(value), ..
            } => self.expr(value),
            _ => {}
        }
        match stmt {
            Stmt::Try {
                body,
                catches,
                finally,
                ..
            } => {
                self.block(body);
                let waits = catches.iter().any(|catch| match &catch.ty {
                    Some(Type::Named { name, .. }) => IMPLICIT.contains(&name.as_str()),
                    Some(_) => false,
                    None => !raises(self.out, body),
                });
                if waits {
                    self.flag("failure", "");
                }
                for catch in catches {
                    let bound = catch.binding.clone();
                    self.caught.extend(bound.clone());
                    self.block(&catch.body);
                    if bound.is_some() {
                        self.caught.pop();
                    }
                }
                self.block(finally);
            }
            _ => {
                for inner in sub_bodies(stmt) {
                    self.block(inner);
                }
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Call { callee, args } => {
                self.call(callee, args);
                match callee.as_ref() {
                    Expr::Name(_) => {}
                    Expr::Field { of, .. } => self.expr(of),
                    other => self.expr(other),
                }
                for arg in args {
                    self.expr(arg);
                }
            }
            Expr::Binary { op, left, right } => {
                self.binary(*op, left, right);
                self.expr(left);
                self.expr(right);
            }
            Expr::Unary { op, operand } => {
                if *op == UnaryOp::Not {
                    self.truth(operand);
                }
                self.expr(operand);
            }
            Expr::Ternary {
                condition,
                then,
                otherwise,
            } => {
                self.truth(condition);
                self.expr(condition);
                self.expr(then);
                self.expr(otherwise);
            }
            Expr::Index { of, index } => {
                self.index(of, index);
                self.expr(of);
                self.expr(index);
            }
            Expr::Template(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(inner) = part {
                        let kind = self.kind(inner);
                        let known = matches!(
                            kind,
                            Some(Type::Int | Type::String | Type::Float | Type::Bool)
                        );
                        if !known && !self.is_caught(inner) {
                            self.flag("written-in", &expr_hint(inner));
                        }
                        self.expr(inner);
                    }
                }
            }
            Expr::Int(text) => self.whole(text),
            Expr::Field { of, .. } | Expr::Await(of) | Expr::Propagate(of) => self.expr(of),
            Expr::Cast { ty, value } => {
                if self.from == Language::Java && cast(self.out, ty).is_none() {
                    self.flag("cast", &expr_hint(ty));
                }
                self.expr(value);
            }
            Expr::Keyword { value, .. } | Expr::InstanceOf { value, .. } => self.expr(value),
            Expr::New { args, .. } => args.iter().for_each(|arg| self.expr(arg)),
            Expr::RecordLit { fields, .. } | Expr::Variant { fields, .. } => {
                fields.iter().for_each(|(_, value)| self.expr(value))
            }
            Expr::Coalesce { value, fallback } => {
                self.expr(value);
                self.expr(fallback);
            }
            Expr::Tuple(items) | Expr::ListLit(items) | Expr::SetLit(items) => {
                items.iter().for_each(|item| self.expr(item))
            }
            Expr::MapLit(entries) => {
                for (key, value) in entries {
                    self.expr(key);
                    self.expr(value);
                }
            }
            Expr::Lambda { body, .. } => self.expr(body),
            Expr::Comprehension {
                element,
                iterable,
                condition,
                ..
            } => {
                self.expr(element);
                self.expr(iterable);
                if let Some(condition) = condition {
                    self.expr(condition);
                }
            }
            _ => {}
        }
    }

    fn truth(&mut self, e: &Expr) {
        if !dynamic(self.from) {
            return;
        }
        match e {
            Expr::Binary {
                op: BinaryOp::And | BinaryOp::Or,
                left,
                right,
            } => {
                self.truth(left);
                self.truth(right);
            }
            Expr::Unary {
                op: UnaryOp::Not,
                operand,
            } => self.truth(operand),
            Expr::Bool(_) => {}
            _ => {
                let fine = match self.kind(e) {
                    Some(Type::Bool) => true,
                    Some(Type::Int | Type::String) => dynamic(self.out.language),
                    _ => false,
                };
                if !fine {
                    self.flag("truth", &expr_hint(e));
                }
            }
        }
    }

    fn binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr) {
        let whole = Expr::Binary {
            op,
            left: Box::new(left.clone()),
            right: Box::new(right.clone()),
        };
        if formed(self.out, self.from, &whole).is_some() {
            return;
        }
        let (l, r) = (self.kind(left), self.kind(right));
        let to = self.out.language;
        let many = |kind: &Option<Type>| holds_many(kind);
        let text = |kind: &Option<Type>| kind == &Some(Type::String);
        let literal = |side: &Expr| matches!(side, Expr::Int(_) | Expr::Float(_));
        let strict = matches!(to, Language::Go | Language::Rust);
        let mixed = matches!(
            (&l, &r),
            (Some(Type::Int), Some(Type::Float)) | (Some(Type::Float), Some(Type::Int))
        );
        let arithmetic = !matches!(op, BinaryOp::And | BinaryOp::Or | BinaryOp::Xor);
        if strict && mixed && arithmetic && !literal(left) && !literal(right) {
            self.flag("mixed", "");
        }
        match op {
            BinaryOp::Eq | BinaryOp::Ne => {
                let held = many(&l) || many(&r) || self.is_record(&l) || self.is_record(&r);
                let alike = matches!(
                    (self.from, to),
                    (Language::Python, Language::Rust) | (Language::Go, Language::Python)
                );
                if held && !alike {
                    self.flag("same", "");
                }
            }
            BinaryOp::And | BinaryOp::Or if dynamic(self.from) => {
                let fine = |kind: &Option<Type>| match kind {
                    Some(Type::Bool) => true,
                    Some(Type::Int | Type::String) => dynamic(to),
                    _ => false,
                };
                if !(fine(&l) && fine(&r)) {
                    self.flag("choice", "");
                }
            }
            BinaryOp::Add => {
                if many(&l) || many(&r) {
                    self.flag("joined", "");
                }
                if to == Language::Rust && (text(&l) || text(&r)) {
                    self.flag("text-plus", "");
                }
                let converts = matches!(self.from, Language::TypeScript | Language::Java);
                if converts && text(&l) != text(&r) {
                    let other = match text(&l) {
                        true => &r,
                        false => &l,
                    };
                    let fine = matches!(
                        (to, other),
                        (Language::Python, Some(Type::Int | Type::Float | Type::Bool))
                            | (Language::TypeScript, Some(Type::Int | Type::Bool))
                    );
                    if !fine {
                        self.flag("mixed-text", "");
                    }
                }
            }
            BinaryOp::Mul
                if self.from == Language::Python
                    && (many(&l) || many(&r) || text(&l) || text(&r)) =>
            {
                self.flag("repeat", "");
            }
            BinaryOp::FloorDiv | BinaryOp::FloorRem
                if strict && (l == Some(Type::Float) || r == Some(Type::Float)) =>
            {
                self.flag("floor", "");
            }
            _ => {}
        }
    }

    fn index(&mut self, of: &Expr, index: &Expr) {
        if lettered(self.out, self.from, of, index).is_some() {
            return;
        }
        if ended(self.out, self.from, of, index).is_none() {
            self.bound_of(index);
        }
        self.letter(of);
    }

    fn bound_of(&mut self, index: &Expr) {
        let negative = match index {
            Expr::Unary {
                op: UnaryOp::Neg, ..
            } => true,
            Expr::Int(text) => text.starts_with('-'),
            _ => false,
        };
        if negative && self.from == Language::Python {
            self.flag("from-end", "");
        }
    }

    fn letter(&mut self, of: &Expr) {
        let bytes = matches!(self.out.language, Language::Go | Language::Rust);
        if self.kind(of) == Some(Type::String) && (bytes || self.from == Language::Go) {
            self.flag("letter", "");
        }
    }

    fn whole(&mut self, text: &str) {
        let Ok(value) = text.replace('_', "").parse::<i128>() else {
            return;
        };
        let fits = match self.out.language {
            Language::TypeScript => value.unsigned_abs() <= 1 << 53,
            Language::Go | Language::Rust => i64::try_from(value).is_ok(),
            _ => true,
        };
        if !fits {
            self.flag("wide", text);
        }
    }

    fn shared(&mut self, value: &Expr) {
        if !matches!(
            value,
            Expr::Name(_) | Expr::Field { .. } | Expr::Index { .. }
        ) {
            return;
        }
        let kind = self.kind(value);
        let record = self.is_record(&kind);
        let list = matches!(kind, Some(Type::List(_)));
        let lost = match self.out.language {
            Language::Go => (list || record) && self.from != Language::Go,
            Language::Rust => holds_many(&kind) || record,
            _ => record && self.from == Language::Go,
        };
        if lost {
            self.flag("shared", &expr_hint(value));
        }
    }

    fn changed(&mut self, target: &Expr) {
        let field = matches!(target, Expr::Field { .. });
        if !field && !matches!(target, Expr::Index { .. }) {
            return;
        }
        let Some(root) = root_of(target) else {
            return;
        };
        if !self.params.contains(root) {
            return;
        }
        let lost = match self.out.language {
            Language::Rust => true,
            Language::Go => field,
            _ => false,
        };
        if lost {
            let root = root.to_string();
            self.flag("grows", &root);
        }
    }

    fn walked(&mut self, iterable: &Expr) {
        match self.kind(iterable) {
            Some(Type::Map(_, _) | Type::Set(_)) => self.flag("order", &expr_hint(iterable)),
            Some(Type::String) if !(dynamic(self.from) && dynamic(self.out.language)) => {
                self.flag("letter", "")
            }
            _ => {}
        }
    }

    fn call(&mut self, callee: &Expr, args: &[Expr]) {
        match callee {
            Expr::Name(name) if shadows_builtin(self.out, name) => {}
            Expr::Name(name) => match (name.as_str(), args) {
                ("print", _) => match options(self.from, args) {
                    Some((_, _, items)) if suffix(self.out.language) != Some("py") => {
                        items.into_iter().for_each(|arg| self.printed(arg))
                    }
                    _ => args.iter().for_each(|arg| self.printed(arg)),
                },
                (name, _) if figure(self.out, self.from, name, args).is_some() => {}
                ("len", [x]) => self.measured(x),
                ("str", [x]) => {
                    let known = matches!(
                        self.kind(x),
                        Some(Type::Int | Type::String | Type::Float | Type::Bool)
                    );
                    if !known && !self.is_caught(x) {
                        self.flag("text-of", &expr_hint(x));
                    }
                }
                ("int" | "float" | "float64", [x]) => {
                    if !matches!(self.kind(x), Some(Type::Int | Type::Float)) {
                        self.flag("number-of", &expr_hint(x));
                    }
                }
                ("slice", [of, from, to]) => {
                    self.bound_of(from);
                    self.bound_of(to);
                    self.letter(of);
                }
                ("trunc", [_]) | ("ushr", [_, _]) | ("super", _) => {}
                (name, _) if name.starts_with("__fr_") => {}
                (name, _) if self.bound.contains(name) || self.params.contains(name) => {}
                (name, _) if figure(self.out, self.from, name, args).is_some() => {}
                (name, _) => self.flag("call", name),
            },
            Expr::Field { of, name } => self.method(of, name, args),
            _ => {}
        }
    }

    fn printed(&mut self, arg: &Expr) {
        if let Expr::Keyword { name, .. } = arg {
            self.flag("print-option", name);
            return;
        }
        if matches!(arg, Expr::Null) {
            if nothing_word(self.from).is_none() {
                self.flag("printed", "null");
            }
            return;
        }
        let kind = self.kind(arg);
        let known = matches!(
            kind,
            Some(Type::Int | Type::String | Type::Float | Type::Bool)
        );
        if !known && !holds_many(&kind) && !self.is_caught(arg) {
            self.flag("printed", &expr_hint(arg));
        }
    }

    fn measured(&mut self, x: &Expr) {
        let to = self.out.language;
        let strict = matches!(to, Language::Go | Language::Rust);
        match self.kind(x) {
            Some(Type::String) => {
                let ascii = matches!(x, Expr::Str(text) if text.is_ascii());
                if self.from == Language::Go && !ascii {
                    self.flag("bytes", &expr_hint(x));
                }
            }
            Some(Type::List(_)) => {}
            Some(Type::Map(_, _) | Type::Set(_)) => {
                if to == Language::TypeScript && !matches!(x, Expr::Name(_)) {
                    self.flag("measure", &expr_hint(x));
                }
            }
            _ => {
                if strict || self.from == Language::Go {
                    self.flag("measure", &expr_hint(x));
                }
            }
        }
    }

    fn method(&mut self, of: &Expr, name: &str, args: &[Expr]) {
        let (of, name, args) = renamed(self.from, of, name, args);
        let spelled = spelling(self.out, self.from, of, name, args.len()).is_some();
        let to = self.out.language;
        let kind = self.kind(of);
        let named = matches!(of, Expr::Name(_));
        let set = named && matches!(kind, Some(Type::Set(_)));
        if CHANGERS.contains(&name) {
            let lost = to == Language::Rust || (to == Language::Go && name == "append");
            if let Some(root) = root_of(of).filter(|root| self.params.contains(*root)) {
                if lost {
                    let root = root.to_string();
                    self.flag("grows", &root);
                }
            }
        }
        let fine = match (name, args) {
            _ if spelled => true,
            ("append", [_]) | ("upper" | "lower" | "strip", []) => true,
            ("join", [_]) => to != Language::Rust || matches!(of, Expr::Str(_)),
            ("contains", [needle]) => match to {
                Language::TypeScript => set || matches!(kind, Some(Type::String | Type::List(_))),
                Language::Go => matches!(kind, Some(Type::String | Type::Set(_))),
                Language::Rust => {
                    set || (kind == Some(Type::String) && matches!(needle, Expr::Str(_)))
                }
                _ => true,
            },
            ("add" | "remove", [_]) if set => true,
            _ => {
                let declared = self.out.methods.contains(name)
                    || self.out.properties.contains(name)
                    || self
                        .out
                        .records
                        .values()
                        .any(|fields| fields.iter().any(|field| field == name));
                declared && (kind.is_none() || self.is_record(&kind))
            }
        };
        if !fine {
            self.flag("method", name);
        }
    }
}
