# Translating Caxi

All user-facing text lives in `crates/core/locales/<tag>.toml` (UTF-8). The files are compiled into `caxi.exe`; nothing is read from disk or downloaded.

```toml
"profiles.delete" = "Delete"
"profiles.confirm_delete" = "Delete the profile “{name}”?"
```

## Add a language

1. Copy `en-US.toml` to e.g. `crates/core/locales/fr.toml` and translate the values. Set `language.native_name` to the language's own name and `format.decimal_separator` to `.` or `,`.
2. Add `info!("fr")` to `LANGUAGES` in `crates/core/src/i18n/language.rs`, at the **end** of the list.
3. Run `cargo test --workspace`. Update the expected list in `native_names_do_not_depend_on_the_current_language`, and remove `fr-FR` from the tests that use it as an unsupported language.

Detection and the language menu pick the new entry up by themselves. Matching uses the primary subtag (`fr-CA` selects `fr`). Two variants of one language (say `pt-PT` beside `pt-BR`), or scripts such as `zh-Hans`/`zh-Hant`, need a finer rule in `Language::from_tag`. The default egui fonts do not cover every script (CJK, for instance): check the rendering.

## Rules

- Keep keys and `{parameters}` exactly; you may move a parameter within the sentence. Never build a sentence by joining translations.
- Do not translate: Caxi, application names, key names (Ctrl, Alt, Shift, Win), URLs, paths, accessibility pattern names.
- Keep labels short and check them in the window at 100 % and 150 % scaling.
- Plurals use two keys, `_one` and `_other`. A language with more plural forms needs code.

## Add a text

Add the key to **all** catalogs. Use `tr("key")` / `tr_args("key", &[..])` for text built while drawing, and `Message::new("key")` for text that is stored. Write keys as string literals: a test checks that every key exists and is used.
