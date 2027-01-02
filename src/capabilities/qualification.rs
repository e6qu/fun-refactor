//! Qualification obligations attached to the live capability registry.
use super::Capability;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Qualification {
    pub scope: &'static str,
    pub admitted_forms: &'static str,
    pub coverage_guide: &'static str,
    pub checks: &'static [&'static str],
    pub independent_check: IndependentCheck,
    pub driver: &'static str,
    pub interfaces: &'static str,
    pub implementation: &'static str,
    pub qualification: &'static str,
    pub agent_validation: &'static str,
    pub release: &'static str,
    pub remaining_obligation: &'static str,
    pub owner: &'static str,
}

#[derive(Debug, Serialize)]
pub struct IndependentCheck {
    pub target: &'static str,
    pub scope: &'static str,
}

impl Capability {
    pub fn qualification(self) -> Qualification {
        use Capability as C;
        let (forms, checks, obligation): (_, &'static [&'static str], _) = match self {
            C::Symbols => (
                "Indexed declarations, lexical references and resolved imports; unresolved names remain explicit.",
                &["tests/qualified_calls.rs", "tests/analysis_boundaries.rs"],
                "Qualify scope and import resolution on complete repository tasks."),
            C::Rename => (
                "Resolved declaration and consumer edits with collision and ambiguity refusal.",
                &["tests/cross_language.rs", "tests/structural_change.rs"],
                "Qualify external-consumer migration and preservation for each admitted rename form."),
            C::SafeDelete => (
                "Declarations whose known references permit deletion; incomplete analysis cannot prove absence.",
                &["tests/analysis_boundaries.rs", "tests/capability_claims.rs"],
                "Qualify deletion with incomplete imports and dynamic consumers."),
            C::Impact => (
                "Indexed affected references and dependency traversal, with unresolved behavior retained.",
                &["tests/change_scope.rs", "tests/analysis_boundaries.rs"],
                "Qualify affected-check selection and invalidation across repository boundaries."),
            C::Restructure => (
                "Language-aware structural patterns and replacements over admitted syntax.",
                &["tests/restructure_languages.rs", "tests/recipe.rs"],
                "Qualify preservation and refusal across declared structural patterns."),
            C::CallGraph => (
                "Source call sites, resolved targets, dispatch candidates and explicit unresolved calls.",
                &["tests/graph_export.rs", "tests/call_graph_cache.rs"],
                "Qualify dispatch uncertainty and dependent graph invalidation on complete tasks."),
            C::Flow | C::Provenance => (
                "Source value origins and supported effects; Python forms have a separate detailed contract.",
                &["tests/flow_forward.rs", "tests/provenance.rs", "tests/flow_summaries.rs"],
                "Qualify alias, mutation, exception and initialization behavior required by promised tasks."),
            C::EntryPoints | C::DeadCode => (
                "Declared entry points and source reachability, including known hierarchy candidates.",
                &["tests/entrypoints_conventions.rs", "tests/hierarchy_reachability.rs"],
                "Qualify implicit entry points without treating unknown external reachability as absence."),
            C::ExtractVariable | C::ExtractFunction => (
                "Admitted expression or statement selections with binding and control-flow constraints.",
                &["tests/extract_effects.rs", "tests/capability_claims.rs"],
                "Qualify evaluation order, escaping bindings and delivery for each extraction form."),
            C::InlineVariable | C::InlineCall => (
                "Admitted binding or call substitutions with effect and evaluation constraints.",
                &["tests/inline_scope.rs", "tests/capability_claims.rs"],
                "Qualify repeated evaluation, capture refusal and complete checked delivery."),
            C::ChangeSignature => (
                "Resolved calls with admitted parameter binding, defaults and evaluation order.",
                &["tests/signature_safety.rs", "tests/signature_config.rs"],
                "Qualify all promised callable forms and consumer updates; dynamic binding remains explicit."),
            C::MicroRewrites => (
                "Named language-specific rewrites whose own predicates admit the selected expression.",
                &["tests/rewrite.rs", "tests/capability_claims.rs"],
                "Qualify each promised rewrite's arithmetic and effect contract."),
            C::OrganizeImports => (
                "Supported import declarations, respecting the language's ordering and binding rules.",
                &["tests/refactor_imports.rs", "tests/capability_claims.rs"],
                "Qualify initialization effects and ambiguous imports before removing or reordering them."),
            C::RemoveFlag => (
                "Admitted constant flag substitution and related branch simplification.",
                &["tests/remove_flag_sweep.rs", "tests/flags.rs"],
                "Qualify partial evaluation, side effects and configuration-linked consumers."),
            C::MoveToFile => (
                "Admitted declarations moved with resolved import and consumer adjustments.",
                &["tests/move_languages.rs", "tests/cross_language.rs"],
                "Qualify package boundaries, visibility and fresh-checkout replay."),
            C::Stitch => (
                "Declared configuration-to-code links; dynamic relationships remain unknown.",
                &["tests/stitch_languages.rs", "tests/cross_language.rs"],
                "Qualify each promised framework and configuration relationship."),
            C::Duplicates => (
                "Structural duplicate candidates in indexed source, not semantic equivalence claims.",
                &["tests/duplicates.rs", "tests/capability_claims.rs"],
                "Qualify candidate discovery and safe downstream extraction as separate operations."),
            C::Translate => (
                "Admitted source/target forms under explicit arithmetic, type and runtime contracts.",
                &["tests/translate_projects.rs", "tests/translate_integer_division.rs", "tests/translate_exceptions.rs"],
                "Qualify complete promised translations with independent execution and unsupported-case refusal."),
            C::Openapi => (
                "Supported route declarations and declared HTTP contracts, not inferred middleware behavior.",
                &["tests/routes.rs", "tests/project_cli.rs"],
                "Qualify promised route and adapter forms with runtime fixtures."),
            C::DeclaredType => (
                "Declared and supported inferred source types; unavailable information remains unknown.",
                &["tests/types.rs", "tests/types_data.rs"],
                "Qualify each promised type form and uncertainty through downstream edits."),
        };
        Qualification {
            scope: "Selected forms only; the independent_check states which forms it runs. The language predicate and exact-input refusal still apply; a driver is not a complete language contract.",
            admitted_forms: forms,
            coverage_guide: if self.agent_form().writes { "docs/refactoring-coverage.md" } else { "docs/analysis-coverage.md" },
            checks,
            independent_check: match self {
                C::Rename | C::ChangeSignature => IndependentCheck {
                    target: "tests/refactoring_behavior.rs",
                    scope: "Selected Python, TypeScript, Go, Rust, Java and shell programs run before and after the edit; unsafe edits must refuse. A lookup by text must draw a warning that names its line. Computed names and other forms stay open.",
                },
                C::SafeDelete
                | C::ExtractVariable
                | C::ExtractFunction
                | C::InlineVariable
                | C::InlineCall
                | C::MicroRewrites
                | C::OrganizeImports
                | C::RemoveFlag
                | C::MoveToFile
                | C::Restructure => IndependentCheck {
                    target: "tests/refactoring_behavior.rs",
                    scope: "Selected Python, TypeScript, Go, Rust, Java and shell programs run before and after the edit; unsafe edits must refuse. Other languages and forms need their own checks.",
                },
                C::Translate => IndependentCheck {
                    target: "tests/translation_behavior.rs",
                    scope: "Selected Python, TypeScript, Go and Java programs run beside their Python, TypeScript, Go and Rust translations. Equal output is required unless the report states what it left out. The report must count a power the target computes its own way. A case marked open must stay reported in some target. Whole numbers that outgrow the target stay open.",
                },
                C::CallGraph | C::EntryPoints | C::DeadCode => IndependentCheck {
                    target: "tests/analysis_behavior.rs",
                    scope: "Selected Python, TypeScript, Go, Rust and Java programs run; the test compares their calls with the graph, the unused list and the unreachable list. Calls through arguments, tables, decorators and operator methods must appear. So must Python constructors of any spelling, special methods and properties read through `self`, and functions held in parameter defaults. So must special methods of an object that a field holds and properties read through `super()`. Names built from text at run time stay open.",
                },
                C::Symbols | C::Impact => IndependentCheck {
                    target: "tests/analysis_behavior.rs",
                    scope: "Selected Python, TypeScript, Go, Rust and Java programs run before and after a rename at every listed reference. Callers that ran must appear in the impact. References marked as guesses and lookups by text stay open.",
                },
                C::Flow => IndependentCheck {
                    target: "tests/analysis_behavior.rs",
                    scope: "Selected Python, TypeScript, Go, Java and Rust programs run on two inputs. The trace must reach each printed value that changed, across calls and default arguments too, or state where it stopped. Other forms stay open.",
                },
                C::Duplicates => IndependentCheck {
                    target: "tests/analysis_behavior.rs",
                    scope: "Selected Python, TypeScript, Go, Java and Rust programs run with each copy put in place of its twin. Copies reported as identical or renamed must leave the output unchanged, and copies reported as shape must change it. The cases cover whole functions and statement runs, in one file and across files. In Python, TypeScript and Rust an import of the first copy also replaces its twin. The output must then stay unchanged unless the report names a definition the copies read apart. Copies outside statement lists and names bound at run time stay open.",
                },
                C::DeclaredType => IndependentCheck {
                    target: "tests/analysis_behavior.rs",
                    scope: "Selected Python, TypeScript, Go, Java and Rust bindings; each stated type must equal the type the running program reports. The bindings cover literals, calls, built-in functions and methods, operators, indexing, loops and unpacked names. TypeScript object literals and Rust values typed by later use stay open.",
                },
                C::Provenance => IndependentCheck {
                    target: "tests/link_behavior.rs",
                    scope: "Selected Terraform locals, YAML aliases and Helm values change; Terraform and Helm report what moved. The trace must list those consumers and no unrelated one, and the named winner must be the value the tool uses. The cases cover tfvars and JSON variable files, object attributes, template variables, whole maps, conditions and named templates. They also cover Terraform module arguments, outputs, defaults, nested and repeated modules. Remote modules, stylesheets and other forms need their own checks.",
                },
                C::Stitch => IndependentCheck {
                    target: "tests/link_behavior.rs",
                    scope: "Selected Python, TypeScript, Go, Java and Rust programs run under the environment Helm renders. A variable is linked when changing it changes the output. The reads cover imports under other names, held objects, constants and unpacked names. The charts cover pipelines, branches, named templates and a loop over a map of values. They also cover a loop over a list of entries and a list written whole. Names built at run time, lists built by a named template and entries from a ConfigMap stay open.",
                },
                C::Openapi => IndependentCheck {
                    target: "tests/link_behavior.rs",
                    scope: "Selected FastAPI apps compared with the document FastAPI serves, and Next.js route files compared with the answers of a running Next.js. The comparison covers parameters, request bodies, form fields, uploads, what dependencies read and prefixes built from text constants. Routes added by a call count, also in a loop over a written list. Prefixes read at run time and loops over computed values stay open.",
                },
            },
            driver: "tests/capability_claims.rs",
            interfaces: "CLI; Python through structured audit, project and task reports. Browser support follows docs/interface-coverage.md and requires native checking for delivery.",
            implementation: "implemented-with-input-boundaries",
            qualification: "linked-checks-require-candidate-execution",
            agent_validation: "R3-comparison-complete-no-general-benefit",
            release: "R5-integrated-candidate-required",
            remaining_obligation: obligation,
            owner: "PLAN.md#r4-complete-missing-workflows",
        }
    }
}
