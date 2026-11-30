//! The strings model (ADR 0220): every user-facing string the Slint markup shows comes from a
//! Fluent locale through the generated `Strings` global. 1.0 ships `en`; `pseudo` is `en`
//! accented and 30 percent longer, for finding clipped or hard-coded text.

use std::borrow::Cow;

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

/// The English messages, the reference every locale is checked against.
pub const EN: &str = include_str!("../locales/en/app.ftl");

/// The locales the app can show.
pub const LOCALES: [&str; 2] = ["en", "pseudo"];

pub struct Bundle(FluentBundle<FluentResource>);

type Transform = Option<fn(&str) -> Cow<'_, str>>;

impl Bundle {
    /// The bundle for `locale`, one of [`LOCALES`].
    pub fn new(locale: &str) -> Result<Self, String> {
        let (lang, transform): (&str, Transform) = match locale {
            "en" => ("en", None),
            "pseudo" => ("en-XA", Some(pseudo)),
            other => {
                return Err(format!(
                    "unknown locale '{other}'; known: {}",
                    LOCALES.join(", ")
                ));
            }
        };
        let id: LanguageIdentifier = lang.parse().map_err(|e| format!("{lang}: {e}"))?;
        let mut bundle = FluentBundle::new(vec![id]);
        bundle.set_use_isolating(false);
        bundle.set_transform(transform);
        let resource =
            FluentResource::try_new(EN.to_string()).map_err(|(_, e)| format!("{e:?}"))?;
        bundle
            .add_resource(resource)
            .map_err(|e| format!("{e:?}"))?;
        Ok(Self(bundle))
    }

    /// Message `id` with `args` as `(variable, value)`. A missing message shows its id, and a
    /// formatting error is an `Err`, so neither passes silently.
    pub fn format(&self, id: &str, args: &[(&str, &str)]) -> Result<String, String> {
        let pattern = self
            .0
            .get_message(id)
            .and_then(|m| m.value())
            .ok_or_else(|| format!("no message '{id}'"))?;
        let mut fluent_args = FluentArgs::new();
        for (k, v) in args {
            fluent_args.set(*k, *v);
        }
        let mut errors = Vec::new();
        let text = self
            .0
            .format_pattern(pattern, Some(&fluent_args), &mut errors);
        if errors.is_empty() {
            Ok(text.into_owned())
        } else {
            Err(format!("{id}: {errors:?}"))
        }
    }

    /// [`Self::format`] for the UI: an error shows as the message id in brackets.
    pub fn text(&self, id: &str, args: &[(&str, &str)]) -> String {
        self.format(id, args).unwrap_or_else(|e| {
            eprintln!("strings: {e}");
            format!("[{id}]")
        })
    }
}

/// The pseudo-locale transform: ASCII letters accented, then padded to 130 percent of the
/// length, so text that is not localized or has no room for longer languages stands out.
pub fn pseudo(s: &str) -> Cow<'_, str> {
    const FROM: &str = "aeiouyAEIOUYcnCNsSzZ";
    const TO: &str = "áéîõüýÅÉÎÕÜÝçñÇÑšŠžŽ";
    let mut out: String = s
        .chars()
        .map(|c| {
            FROM.chars()
                .position(|f| f == c)
                .map_or(c, |i| TO.chars().nth(i).unwrap_or(c))
        })
        .collect();
    let pad = (s.chars().count() * 3).div_ceil(10);
    out.extend(std::iter::repeat_n('~', pad));
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_formats_its_variables() {
        let b = Bundle::new("en").unwrap();
        assert_eq!(
            b.format("pair", &[("first", "a"), ("second", "b")])
                .unwrap(),
            "a, b"
        );
        assert!(b.format("pair", &[("first", "a")]).is_err());
        assert!(b.format("no-such-message", &[]).is_err());
        assert_eq!(b.text("no-such-message", &[]), "[no-such-message]");
    }

    #[test]
    fn pseudo_is_accented_and_thirty_percent_longer() {
        assert_eq!(pseudo("Close"), "Çlõšé~~");
        let b = Bundle::new("pseudo").unwrap();
        let en = Bundle::new("en").unwrap();
        let (p, e) = (b.text("close", &[]), en.text("close", &[]));
        assert!(p.chars().count() * 10 >= e.chars().count() * 13, "{p}");
        assert!(Bundle::new("xx").is_err());
    }
}
