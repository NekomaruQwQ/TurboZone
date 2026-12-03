use euclid::default::Size2D;
use schemars::JsonSchema;
use serde::Deserialize;
use serde::Serialize;
use smol_str::SmolStr;
use smol_str::StrExt as _;

/// Largest physical-pixel dimension accepted from serialized configuration.
///
/// This is a product sanity bound rather than a native-platform guarantee.
/// Window operations remain fallible because compositors and applications
/// may impose lower limits dynamically.
pub const MAX_SIZE_DIMENSION: i32 = 0x4000;

/// Returns whether a value is the default value of its type.
///
/// This is useful for `skip_serializing_if` and `skip_deserializing_if`
/// attributes on serde fields.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    value == &T::default()
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "required by the serde derive macro")]
#[expect(
    dead_code,
    reason = "kept for symmetry and future use")]
mod fn_bool {
    pub const fn is_true(value: &bool) -> bool { *value }
    pub const fn is_false(value: &bool) -> bool { !*value }
    pub const fn get_false() -> bool { false }
    pub const fn get_true() -> bool { true }
}

/// Complete TurboZone configuration.
///
/// Unknown fields in any part of the configuration are rejected. The
/// engine crate verifies each rule before use and keeps valid rules
/// with their authored values.
///
/// Sizes use euclid geometry directly. Its Serde tuple representation
/// preserves authored `[width, height]` arrays; Schemars overrides retain
/// that wire contract and its dimension limits independently of the runtime
/// geometry type.
#[derive(Debug, Clone)]
#[derive(Default)]
#[derive(JsonSchema)]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Rules that match from highest priority to lowest, then by declaration
    /// order for ties.
    ///
    /// Invalid rules do not reject the complete configuration.
    #[serde(default)]
    pub rules: Vec<Rule>,
}

/// One rule pairing filters with the actions they enable.
///
/// The engine owns verified rules and interprets patterns on demand;
/// presentation consumes its derived action availability without resolving
/// authored rules.
///
/// This type does not implement `Default`: a rule needs an authored name,
/// and omitted fields take their defaults only through deserialization.
#[derive(Debug, Clone)]
#[derive(JsonSchema)]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    // ---- Metadata ----
    /// Required unique identifier, also used in persistent UI section
    /// identity.
    ///
    /// Runtime validation applies: `^[a-z0-9_-]+(?:\.[a-z0-9_-]+)*$`.
    pub name: SmolStr,

    // ---- Filters ----
    /// Higher priorities win; defaults to zero, with declaration order
    /// breaking ties.
    #[serde(default)]
    #[serde(skip_serializing_if = "is_default")]
    pub priority: i64,
    /// Program filters.
    #[serde(default)]
    #[serde(skip_serializing_if = "is_default")]
    pub program: ProgramFilter,
    /// Window filters.
    #[serde(default)]
    #[serde(skip_serializing_if = "is_default")]
    pub window: WindowFilter,

    // ---- Actions ----
    /// Enables moving the window, currently only through the "center" button;
    /// defaults to true.
    #[serde(rename = "move")]
    #[serde(default = "fn_bool::get_true")]
    #[serde(skip_serializing_if = "fn_bool::is_true")]
    pub relocate: bool,
    /// Resize options for the window.
    #[serde(default)]
    #[serde(skip_serializing_if = "is_default")]
    pub resize: ResizeOptions,
}

/// Resize behavior: disabled, an exact target, or a size selector.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(JsonSchema)]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(untagged)]
pub enum ResizeOptions {
    /// `false` disables resizing; `true` enables the selector without bounds.
    Boolean(bool),
    /// Exact target size; disables the selector.
    Exact {
        /// Exact client-area `[width, height]` in physical pixels.
        #[schemars(with = "[i32; 2]")]
        #[schemars(inner(range(min = 1, max = MAX_SIZE_DIMENSION)))]
        exact: Size2D<i32>,
    },
    /// Shorthand for a selector with only a default and no bounds.
    SelectorDefault(
        /// Target client-area `[width, height]` in physical pixels.
        #[schemars(with = "[i32; 2]")]
        #[schemars(inner(range(min = 1, max = MAX_SIZE_DIMENSION)))]
        Size2D<i32>,
    ),
    /// Selector with an optional default and inclusive bounds; omitted
    /// bounds are unrestricted.
    Selector(ResizeSelector),
}

impl Default for ResizeOptions {
    fn default() -> Self {
        Self::Boolean(false)
    }
}

impl ResizeOptions {
    /// Returns the exact target or a selector default within its inclusive
    /// bounds.
    ///
    /// Verification rejects rules whose default lies outside those bounds;
    /// this query still fails closed for manually constructed, unverified
    /// values.
    pub fn primary_size(&self) -> Option<Size2D<i32>> {
        match *self {
            Self::Boolean(_) =>
                None,
            Self::Exact { exact } =>
                Some(exact),
            Self::SelectorDefault(default) =>
                Some(default),
            Self::Selector(ref selector) =>
                selector
                    .default
                    .filter(|&size| selector.allows_size(size)),
        }
    }

    /// Returns selector settings for enabled selector modes, synthesizing
    /// shorthand.
    ///
    /// The result contains only small optional sizes; no heap storage or
    /// cached runtime representation is needed. Exact and disabled modes
    /// have no selector.
    pub fn selector(&self) -> Option<ResizeSelector> {
        match *self {
            Self::Boolean(false) |
            Self::Exact { .. } =>
                None,
            Self::Boolean(true) =>
                Some(ResizeSelector::default()),
            Self::SelectorDefault(default) =>
                Some(ResizeSelector {
                    default: Some(default),
                    ..Default::default()
                }),
            Self::Selector(ref selector) =>
                Some(selector.clone()),
        }
    }
}

/// Selector defaults and inclusive bounds; omitted bounds are unrestricted.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(Default)]
#[derive(JsonSchema)]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResizeSelector {
    /// Primary target `[width, height]` in physical pixels; rejected if
    /// outside min/max.
    #[schemars(with = "Option<[i32; 2]>")]
    #[schemars(inner(range(min = 1, max = MAX_SIZE_DIMENSION)))]
    pub default: Option<Size2D<i32>>,

    /// Inclusive minimum `[width, height]` for the default and menu
    /// choices, in physical pixels.
    #[schemars(with = "Option<[i32; 2]>",)]
    #[schemars(inner(range(min = 1, max = MAX_SIZE_DIMENSION)))]
    pub min: Option<Size2D<i32>>,

    /// Inclusive maximum `[width, height]` for the default and menu
    /// choices, in physical pixels; rejected if smaller than min on
    /// either axis.
    #[schemars(with = "Option<[i32; 2]>")]
    #[schemars(inner(range(min = 1, max = MAX_SIZE_DIMENSION)))]
    pub max: Option<Size2D<i32>>,
}

impl ResizeSelector {
    /// Returns whether a positive size is within all configured selector
    /// bounds.
    pub const fn allows_size(&self, size: Size2D<i32>) -> bool {
        if size.width <= 0 || size.height <= 0 {
            return false;
        }

        if let Some(min) = self.min && (
            size.width < min.width ||
            size.height < min.height) {
            return false;
        }

        if let Some(max) = self.max && (
            size.width > max.width ||
            size.height > max.height) {
            return false;
        }

        true
    }
}

/// Program filters; every specified pattern must match.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(Default)]
#[derive(JsonSchema)]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProgramFilter {
    /// Matches the program filename case-insensitively.
    pub name: Option<Pattern>,
    /// Matches the full program path case-insensitively using forward
    /// slashes.
    pub path: Option<Pattern>,
}

/// Window filters; every specified filter must match.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(Default)]
#[derive(JsonSchema)]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WindowFilter {
    /// Matches the window title case-sensitively.
    pub title: Option<Pattern>,

    /// Matches windows with an inclusive minimum client-area `[width, height]`
    /// in physical pixels.
    #[schemars(with = "Option<[i32; 2]>")]
    #[schemars(inner(range(min = 1, max = MAX_SIZE_DIMENSION)))]
    pub min: Option<Size2D<i32>>,

    /// Matches windows with an inclusive maximum client-area `[width, height]`
    /// in physical pixels.
    #[schemars(with = "Option<[i32; 2]>")]
    #[schemars(inner(range(min = 1, max = MAX_SIZE_DIMENSION)))]
    pub max: Option<Size2D<i32>>,
}

/// String patterns for program and window filters.
/// Glob patterns and Regexes are planned but not yet supported.
///
/// Authored literals remain unchanged through validation and matching.
/// Callers choose the case policy for their field; comparisons need no
/// compiled predicates.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[derive(schemars::JsonSchema)]
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[serde(untagged)]
pub enum Pattern {
    /// Matches the exact string.
    Exact(SmolStr),
    /// Matches all of the specified constraints; at least one must be
    /// nonempty.
    Partial {
        /// Literal prefix; empty means omitted.
        #[serde(default)]
        #[serde(skip_serializing_if = "is_default")]
        starts_with: SmolStr,
        /// Literal suffix; empty means omitted.
        #[serde(default)]
        #[serde(skip_serializing_if = "is_default")]
        ends_with: SmolStr,
        /// Literal substring; empty means omitted.
        #[serde(default)]
        #[serde(skip_serializing_if = "is_default")]
        contains: SmolStr,
    }
}

impl Pattern {
    /// Matches literal text case-sensitively, ANDing every nonempty partial
    /// component.
    ///
    /// Empty exact strings can match empty input. Entirely empty partial
    /// patterns fail closed even when a caller constructs one without config
    /// verification.
    pub fn matches(&self, input: &str) -> bool {
        match *self {
            Self::Exact(ref pattern) => input == pattern,
            Self::Partial {
                ref starts_with,
                ref ends_with,
                ref contains,
            } => {
                !(
                    starts_with.is_empty() &&
                    ends_with.is_empty() &&
                    contains.is_empty())
                    && (starts_with.is_empty() ||
                        input.starts_with(starts_with.as_str()))
                    && (ends_with.is_empty() ||
                        input.ends_with(ends_with.as_str()))
                    && (contains.is_empty() ||
                        input.contains(contains.as_str()))
            }
        }
    }

    /// Matches using ASCII lowercase conversion on both sides.
    ///
    /// Convert input once per call and literals only when their predicate is
    /// needed.
    ///
    /// Only ASCII letters fold; every other character, including non-ASCII
    /// letters, must match exactly. Configured text is never mutated.
    pub fn matches_ignore_case(&self, input: &str) -> bool {
        let input = input.to_ascii_lowercase_smolstr();
        match *self {
            Self::Exact(ref pattern) =>
                input == pattern.to_ascii_lowercase_smolstr(),
            Self::Partial {
                ref starts_with,
                ref ends_with,
                ref contains,
            } => {
                !(
                    starts_with.is_empty() &&
                    ends_with.is_empty() &&
                    contains.is_empty())
                    && (starts_with.is_empty() ||
                        input.starts_with(
                            starts_with
                                .to_ascii_lowercase_smolstr()
                                .as_str()))
                    && (ends_with.is_empty() ||
                        input.ends_with(
                            ends_with
                                .to_ascii_lowercase_smolstr()
                                .as_str()))
                    && (contains.is_empty() ||
                        input.contains(
                            contains
                                .to_ascii_lowercase_smolstr()
                                .as_str()))
            }
        }
    }
}
