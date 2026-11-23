//! The themes that come inside the binary. Each one is a `.conf` text read only when a
//! file asks for it with `theme = name`.

/// The name of each theme and its text, in alphabetical order.
pub(crate) const THEMES: &[(&str, &str)] = &[
    ("dracula", include_str!("../themes/dracula.conf")),
    ("gruvbox-dark", include_str!("../themes/gruvbox-dark.conf")),
    (
        "solarized-dark",
        include_str!("../themes/solarized-dark.conf"),
    ),
    ("tokyo-night", include_str!("../themes/tokyo-night.conf")),
];

/// The text of the theme called `name`.
pub(crate) fn theme(name: &str) -> Option<&'static str> {
    THEMES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, text)| *text)
}

/// The names of the themes, for messages.
pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    THEMES.iter().map(|(name, _)| *name)
}

/// Whether `value` of a `theme` line is a path and not the name of a theme: it has a
/// `/`, starts with `~` or ends with `.conf`.
pub(crate) fn is_path(value: &str) -> bool {
    value.contains('/') || value.starts_with('~') || value.ends_with(".conf")
}
