//! Validation of the draft configuration shown in the settings window.
//! Anything reported here blocks "Aplicar", so an invalid value can never
//! reach the engine or the config file.

use caxi_core::{
    parse_site_input, validate_alphabet, Config, Hotkey, Matcher, Message, Overrides, ScrollKeys,
    Settings,
};

use crate::text;

fn problem(key: &'static str, who: &Message) -> Message {
    Message::new(key).msg("who", who.clone())
}

fn check_hotkey(out: &mut Vec<Message>, who: &Message, key: &'static str, h: &Hotkey) {
    if let Err(e) = h.validate() {
        out.push(problem(key, who).msg("error", text::hotkey_error(&e)));
    }
}

fn check_scroll_keys(out: &mut Vec<Message>, who: &Message, k: &ScrollKeys) {
    if let Err(e) = k.validate() {
        out.push(problem("validation.scroll_keys", who).msg("error", e));
    }
}

fn check_settings(out: &mut Vec<Message>, who: &Message, s: &Settings) {
    if let Err(e) = validate_alphabet(&s.alphabet) {
        out.push(problem("validation.alphabet", who).msg("error", text::alphabet_error(&e)));
    }
    check_hotkey(out, who, "validation.hint_hotkey", &s.hint_hotkey);
    check_hotkey(out, who, "validation.taskbar_hotkey", &s.taskbar_hotkey);
    check_hotkey(
        out,
        who,
        "validation.scroll_hotkey",
        &s.scroll_toggle_hotkey,
    );
    for c in s.hotkey_conflicts() {
        out.push(
            problem("validation.same_hotkey", who)
                .arg("hotkey", text::hotkey(&c.hotkey))
                .msg("a", Message::new(c.a))
                .msg("b", Message::new(c.b)),
        );
    }
    for (function, hotkey) in s.single_key_scroll_clashes() {
        out.push(
            problem("validation.single_scroll_key", who)
                .arg("hotkey", text::hotkey(&hotkey))
                .msg("a", Message::new(function)),
        );
    }
    check_scroll_keys(out, who, &s.scroll.keys);
}

fn describe(o: &Overrides) -> bool {
    !o.is_empty()
}

/// Problems of `c`; empty means it can be applied.
pub fn problems(c: &Config) -> Vec<Message> {
    let mut out = Vec::new();
    check_settings(&mut out, &Message::new("validation.who_global"), &c.global);

    for p in &c.profiles {
        let who = Message::new("validation.who_profile").arg("name", &p.name);
        if p.name.trim().is_empty() {
            out.push(Message::new("validation.unnamed"));
        }
        if !p.matcher_is_complete() {
            out.push(match &p.matcher {
                Matcher::App(_) => problem("validation.missing_exe", &who),
                Matcher::Site(s) => {
                    let why = parse_site_input(&s.host)
                        .err()
                        .map_or_else(|| Message::raw(""), |e| e.message());
                    problem("validation.site", &who).msg("error", why)
                }
            });
        }
        if describe(&p.overrides) {
            // Validate what the profile would actually use.
            let mut eff = c.global.clone();
            p.overrides.apply_to(&mut eff);
            if p.overrides.alphabet.is_some()
                || p.overrides.hint_hotkey.is_some()
                || p.overrides.taskbar_hotkey.is_some()
                || p.overrides.scroll_toggle_hotkey.is_some()
                || p.overrides.scroll.keys.is_some()
            {
                check_settings(&mut out, &who, &eff);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use caxi_core::{Language, Profile};

    fn pt(m: &Message) -> String {
        m.render(Language::PT_BR)
    }

    #[test]
    fn default_config_is_valid() {
        assert!(problems(&Config::default()).is_empty());
    }

    #[test]
    fn reports_bad_alphabet_and_duplicate_hotkeys() {
        let mut c = Config::default();
        c.global.alphabet = "aa".into();
        c.global.taskbar_hotkey = c.global.hint_hotkey;
        let p = problems(&c);
        assert_eq!(p.len(), 2, "{p:?}");
        assert!(p.iter().any(|m| pt(m).contains("letras")));
        assert!(p.iter().any(|m| pt(m).contains("mesmo atalho")));
    }

    #[test]
    fn reports_conflicting_scroll_keys() {
        let mut c = Config::default();
        c.global.scroll.keys.up = c.global.scroll.keys.down;
        assert!(problems(&c)
            .iter()
            .any(|m| pt(m).contains("teclas de rolagem")));
    }

    #[test]
    fn profile_needs_a_target_and_valid_overrides() {
        let mut c = Config::default();
        c.profiles.push(Profile::default()); // app profile without executable
        let mut site = Profile::new_site("S", "a.com");
        site.overrides.alphabet = Some("zz".into());
        c.profiles.push(site);
        let p = problems(&c);
        assert!(p.iter().any(|m| pt(m).contains("executável")), "{p:?}");
        assert!(p.iter().any(|m| pt(m).contains("letras")), "{p:?}");
    }

    #[test]
    fn profile_hotkey_override_that_collides_is_reported() {
        let mut c = Config::default();
        let mut p = Profile::new_app("X", "x.exe");
        p.overrides.taskbar_hotkey = Some(c.global.hint_hotkey);
        c.profiles.push(p);
        assert!(problems(&c).iter().any(|m| pt(m).contains("mesmo atalho")));
    }
}
