use crate::lang::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Style {
    low: i32,
    high: i32,
    whole: &'static str,
    bare: &'static str,
    marker: &'static str,
    plus: &'static str,
    pad: usize,
    nan: &'static str,
    up: &'static str,
    down: &'static str,
    zero: &'static str,
    minus_zero: &'static str,
    two_digits: bool,
    list: Option<(&'static str, &'static str, &'static str, bool)>,
}

const PYTHON_STYLE: Style = Style {
    low: -4,
    high: 16,
    whole: ".0",
    bare: "",
    marker: "e",
    plus: "+",
    pad: 2,
    nan: "nan",
    up: "inf",
    down: "-inf",
    zero: "0.0",
    minus_zero: "-0.0",
    two_digits: false,
    list: Some((", ", "True", "False", false)),
};

const SCRIPT_STYLE: Style = Style {
    low: -6,
    high: 21,
    whole: "",
    bare: "",
    marker: "e",
    plus: "+",
    pad: 1,
    nan: "NaN",
    up: "Infinity",
    down: "-Infinity",
    zero: "0",
    minus_zero: "0",
    two_digits: false,
    list: None,
};

const GO_STYLE: Style = Style {
    low: -4,
    high: 6,
    whole: "",
    bare: "",
    marker: "e",
    plus: "+",
    pad: 2,
    nan: "NaN",
    up: "+Inf",
    down: "-Inf",
    zero: "0",
    minus_zero: "-0",
    two_digits: false,
    list: Some((" ", "true", "false", true)),
};

const JAVA_STYLE: Style = Style {
    low: -3,
    high: 7,
    whole: ".0",
    bare: ".0",
    marker: "E",
    plus: "",
    pad: 1,
    nan: "NaN",
    up: "Infinity",
    down: "-Infinity",
    zero: "0.0",
    minus_zero: "-0.0",
    two_digits: true,
    list: Some((", ", "true", "false", true)),
};

const PYTHON_HELPER: &str = include_str!("float_text/python.txt");

const PYTHON_TWO_DIGITS: &str = include_str!("float_text/python_two_digits.txt");

const TS_HELPER: &str = include_str!("float_text/typescript.txt");

const TS_TWO_DIGITS: &str = include_str!("float_text/typescript_two_digits.txt");

const GO_HELPER: &str = include_str!("float_text/go.txt");

const GO_TWO_DIGITS: &str = include_str!("float_text/go_two_digits.txt");

const RUST_HELPER: &str = include_str!("float_text/rust.txt");

const RUST_TWO_DIGITS: &str = include_str!("float_text/rust_two_digits.txt");

fn family(language: Language) -> Option<(Style, u8)> {
    match language {
        Language::Python => Some((PYTHON_STYLE, 0)),
        Language::TypeScript | Language::Tsx => Some((SCRIPT_STYLE, 1)),
        Language::Go => Some((GO_STYLE, 2)),
        Language::Java => Some((JAVA_STYLE, 3)),
        _ => None,
    }
}

fn template(to: Language) -> Option<(&'static str, &'static str, &'static str)> {
    match to {
        Language::Python => Some(("_fr_show_float", PYTHON_HELPER, PYTHON_TWO_DIGITS)),
        Language::TypeScript | Language::Tsx => Some(("frShowFloat", TS_HELPER, TS_TWO_DIGITS)),
        Language::Go => Some(("frShowFloat", GO_HELPER, GO_TWO_DIGITS)),
        Language::Rust => Some(("fr_show_float", RUST_HELPER, RUST_TWO_DIGITS)),
        _ => None,
    }
}

impl Style {
    pub(super) fn listing(self) -> Option<(&'static str, &'static str, &'static str, bool)> {
        self.list
    }
}

pub(super) fn style(from: Language, to: Language) -> Option<Style> {
    let (style, source) = family(from)?;
    template(to)?;
    let same = family(to).is_some_and(|(_, target)| target == source);
    (!same).then_some(style)
}

pub(super) fn same_text(from: Language, to: Language) -> bool {
    match (family(from), family(to)) {
        (Some((_, source)), Some((_, target))) => source == target,
        _ => from == to,
    }
}

pub(super) fn name(to: Language) -> Option<&'static str> {
    template(to).map(|(name, _, _)| name)
}

pub(super) fn helper(to: Language, style: Style) -> Option<String> {
    let (_, text, two_digits) = template(to)?;
    let refine = match style.two_digits {
        true => two_digits,
        false => "",
    };
    Some(
        text.replace("@refine@", refine)
            .replace("@low@", &style.low.to_string())
            .replace("@high@", &style.high.to_string())
            .replace("@whole@", style.whole)
            .replace("@bare@", style.bare)
            .replace("@marker@", style.marker)
            .replace("@plus@", style.plus)
            .replace("@pad@", &style.pad.to_string())
            .replace("@nan@", style.nan)
            .replace("@up@", style.up)
            .replace("@down@", style.down)
            .replace("@zero@", style.zero)
            .replace("@minus_zero@", style.minus_zero),
    )
}
