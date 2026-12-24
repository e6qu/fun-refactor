use crate::lang::Language;

pub(super) const POWER: &str = "__fr_pow";

pub(super) const WHOLE_POWER: &str = "__fr_whole_pow";

pub(super) fn list(to: Language, list: &str, item: &str, between: &str) -> Option<String> {
    let text = match to {
        Language::Python => include_str!("snippets/list_python.txt"),
        Language::TypeScript | Language::Tsx => include_str!("snippets/list_typescript.txt"),
        Language::Go => include_str!("snippets/list_go.txt"),
        Language::Rust => include_str!("snippets/list_rust.txt"),
        _ => return None,
    };
    Some(
        text.replace("@between@", between)
            .replace("@item@", item)
            .replace("@list@", list),
    )
}

pub(super) fn whole_power(to: Language, base: &str, power: &str) -> Option<String> {
    let text = match to {
        Language::Python => include_str!("snippets/power_python.txt"),
        Language::TypeScript | Language::Tsx => include_str!("snippets/power_typescript.txt"),
        Language::Go => include_str!("snippets/power_go.txt"),
        Language::Rust => include_str!("snippets/power_rust.txt"),
        Language::Java => include_str!("snippets/power_java.txt"),
        Language::Zig => include_str!("snippets/power_zig.txt"),
        _ => return None,
    };
    Some(text.replace("@base@", base).replace("@power@", power))
}

pub(super) fn power(to: Language, base: &str, power: &str) -> Option<String> {
    Some(match to {
        Language::Python => format!("({base} ** {power})"),
        Language::TypeScript | Language::Tsx | Language::Java => {
            format!("Math.pow({base}, {power})")
        }
        Language::Go => format!("math.Pow(float64({base}), float64({power}))"),
        Language::Rust => format!("(({base}) as f64).powf(({power}) as f64)"),
        Language::Zig => format!("std.math.pow(f64, {base}, {power})"),
        _ => return None,
    })
}
