//! The HTML pages. Maud escapes every value put into them.

use std::time::{Duration, UNIX_EPOCH};

use maud::{DOCTYPE, Html, html};

use crate::store::{MAX_PASTES, Meta};
use crate::{MAX_TEXT, MAX_TITLE, NewPaste, User};

const SIGN_IN: &str = "/.smallrun/login?next=/";

fn layout(title: &str, user: Option<&User>, body: Html) -> Html {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) }
                link rel="stylesheet" href="/style.css";
            }
            body {
                header {
                    a.brand href="/" { "Pastebin" }
                    @if let Some(user) = user { span.muted { (user.name) } }
                }
                main { (body) }
            }
        }
    }
}

pub fn welcome() -> Html {
    layout(
        "Pastebin",
        None,
        html! {
            h1 { "Share a text with a link" }
            p {
                "Paste a text of up to 256 KB and get an address that is hard to guess. "
                "Anyone who has the address can read the text, with line numbers or as plain text."
            }
            p {
                "You choose whether it is kept for a day, a week or a month. After that it is gone. "
                "You can also delete it earlier."
            }
            p { a.button href=(SIGN_IN) { "Sign in to paste" } }
        },
    )
}

/// The form and the person's pastes. After an error, `form` holds what they sent.
pub fn home(user: &User, pastes: &[(String, Meta)], form: &NewPaste, error: Option<&str>) -> Html {
    layout(
        "Pastebin",
        Some(user),
        html! {
            h1 { "New paste" }
            @if let Some(error) = error { p.error role="alert" { (error) } }
            form method="post" action="/pastes" {
                label for="title" { "Title (optional)" }
                input #title name="title" maxlength=(MAX_TITLE) value=(form.title);
                label for="text" { "Text" }
                // A browser drops the first line break in a textarea, so add one.
                textarea #text name="text" rows="12" maxlength=(MAX_TEXT) required spellcheck="false" {
                    "\n" (form.text)
                }
                label for="keep" { "Keep it for" }
                select #keep name="keep" {
                    @for (value, label) in [("day", "A day"), ("week", "A week"), ("month", "A month")] {
                        option value=(value) selected[form.keep == value] { (label) }
                    }
                }
                button { "Create paste" }
            }

            h2 { "Your pastes " span.muted { (pastes.len()) " of " (MAX_PASTES) } }
            @if pastes.is_empty() { p.muted { "You have no pastes yet." } }
            ul.pastes {
                @for (id, meta) in pastes {
                    li {
                        div {
                            a href={ "/p/" (id) } { (title_of(meta)) }
                            div.muted { "Ends " (date(meta.ends)) }
                        }
                        form method="post" action={ "/p/" (id) "/delete" } {
                            button.quiet aria-label={ "Delete " (title_of(meta)) } { "Delete" }
                        }
                    }
                }
            }
        },
    )
}

pub fn paste(user: Option<&User>, id: &str, meta: &Meta, text: &str) -> Html {
    layout(
        title_of(meta),
        user,
        html! {
            h1 { (title_of(meta)) }
            p.muted {
                "Ends " (date(meta.ends)) " · " a href={ "/p/" (id) "/raw" } { "Plain text" }
            }
            div.code {
                pre.numbers aria-hidden="true" {
                    @for number in 1..=text.lines().count() { (number) "\n" }
                }
                // A browser drops the first line break in a pre, so add one.
                pre tabindex="0" { "\n" (text) }
            }
        },
    )
}

pub fn message(title: &str, text: &str, sign_in: bool) -> Html {
    layout(
        title,
        None,
        html! {
            h1 { (title) }
            p { (text) }
            p {
                @if sign_in { a.button href=(SIGN_IN) { "Sign in" } }
                @else { a href="/" { "Go to the start page" } }
            }
        },
    )
}

fn title_of(meta: &Meta) -> &str {
    if meta.title.is_empty() {
        "Untitled"
    } else {
        &meta.title
    }
}

fn date(seconds: u64) -> String {
    httpdate::fmt_http_date(UNIX_EPOCH + Duration::from_secs(seconds))
}
